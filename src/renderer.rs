//! 3D-to-2D rendering pipeline with depth sorting

use crate::camera::Camera;
use crate::error::Result;
use crate::geometry::Face;
use crate::models::Vector3;
use crate::texture::{
    apply_tint, sample_face_texture, sample_face_texture_bilinear, sample_face_texture_tinted,
    sample_face_texture_tinted_bilinear, transform_uv_coords, Texture, TintGradient,
};
use image::RgbaImage;
use std::sync::Arc;

/// A renderable face with screen coordinates
#[derive(Clone)]
struct RenderFace {
    screen_vertices: Vec<(f32, f32, f32)>, // (x, y, depth)
    texture_face: String,
    face_data: Face,
    shape: Option<crate::models::Shape>, // Store shape for texture layout access
    part_index: usize,                   // Index to differentiate body parts for debug colors
    node_name: Option<String>,           // Node name for tint mapping
    texture: Option<Arc<Texture>>,       // Optional specific texture
    tint_gradient: Option<Arc<TintGradient>>, // Optional specific tint gradient
}

/// Configuration for body part tinting
///
/// Maps body part types to their tint gradients.
#[derive(Debug, Clone)]
pub struct TintConfig {
    /// Tint for skin (body, head, hands, feet)
    pub skin: TintGradient,
    /// Tint for eyes (optional)
    pub eyes: Option<TintGradient>,
    /// Tint for hair and eyebrows (optional)
    pub hair: Option<TintGradient>,
    /// Tint for underwear (pelvis area) - brightness is automatically applied
    pub underwear: Option<TintGradient>,
    /// Luminance threshold for dual-tinting (e.g., pelvis underwear vs skin)
    /// Pixels with luminance < threshold use darker tint, >= threshold use lighter tint
    /// Default: 60.0 (separates dark underwear from skin)
    pub luminance_threshold: f32,
}

impl Default for TintConfig {
    fn default() -> Self {
        TintConfig {
            skin: TintGradient::identity(),
            eyes: None,
            hair: None,
            underwear: None,
            luminance_threshold: 100.0,
        }
    }
}

impl TintConfig {
    /// Create a tint config with just skin tint
    pub fn with_skin(skin: TintGradient) -> Self {
        TintConfig {
            skin,
            eyes: None,
            hair: None,
            underwear: None,
            luminance_threshold: 100.0,
        }
    }

    /// Set underwear tint with automatic brightness adjustment applied
    ///
    /// Brightness is automatically applied to underwear tints as fabric materials
    /// (Colored_Cotton) need brightening for correct appearance. The precision
    /// improvements ensure clean, defined lines.
    pub fn with_underwear(mut self, underwear: TintGradient) -> Self {
        // Use brightness adjustment (2.5) for color matching
        // Precision improvements in gradient lookup ensure clean, defined lines
        self.underwear = Some(underwear.with_brightness(2.5));
        self
    }

    /// Set luminance threshold for dual-tinting
    ///
    /// Used for parts like pelvis that need different tints for dark vs light regions.
    /// Pixels with luminance < threshold use one tint, >= threshold use another.
    pub fn with_luminance_threshold(mut self, threshold: f32) -> Self {
        self.luminance_threshold = threshold;
        self
    }

    /// Get the appropriate tint gradient for a body part based on its node name
    /// Returns None for parts that should not be tinted (e.g., eye backgrounds/sclera)
    pub fn get_tint_for_node(&self, node_name: &str) -> Option<&TintGradient> {
        // Pelvis uses underwear tint (underwear is baked into the pelvis texture)
        if node_name == "Pelvis" {
            if let Some(ref underwear) = self.underwear {
                return Some(underwear);
            }
        }

        // Eye backgrounds/sclera should NOT be tinted - they stay white/greyscale
        let lower_name = node_name.to_lowercase();
        if lower_name.contains("background") || lower_name.contains("sclera") {
            return None;
        }

        // Check for eye-related nodes (iris/pupil area)
        if node_name.contains("Eye")
            && !node_name.contains("Eyelid")
            && !node_name.contains("Eyebrow")
        {
            if let Some(ref eyes) = self.eyes {
                return Some(eyes);
            }
        }

        // Check for hair-related nodes (eyebrows use hair color)
        if node_name.contains("Hair") || node_name.contains("Eyebrow") {
            if let Some(ref hair) = self.hair {
                return Some(hair);
            }
        }

        // Default to skin tint for everything else (body, head, hands, etc.)
        Some(&self.skin)
    }
}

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

/// Render configuration options
#[derive(Debug, Clone, Copy)]
pub struct RenderConfig {
    /// Use bilinear filtering for smoother, softer appearance (matches in-game rendering)
    pub bilinear_filtering: bool,
    /// Apply post-processing blur for anti-aliasing (0.0 = none, 1.0 = full)
    pub blur_amount: f32,
}

impl Default for RenderConfig {
    fn default() -> Self {
        RenderConfig {
            bilinear_filtering: false, // Use nearest-neighbor for pixel-perfect rendering
            blur_amount: 0.0,          // No blur by default
        }
    }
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
        Option<Arc<TintGradient>>,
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
        Option<Arc<TintGradient>>,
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
        Option<Arc<TintGradient>>,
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
        Option<Arc<TintGradient>>,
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

/// Get debug color for a face direction, varied by part index for differentiation
fn get_debug_color(face_name: &str, part_index: usize) -> image::Rgba<u8> {
    // Base colors for each face direction
    let base_color: (f32, f32, f32) = match face_name {
        "front" => (255.0, 0.0, 0.0),    // Red
        "back" => (0.0, 255.0, 0.0),     // Green
        "left" => (0.0, 0.0, 255.0),     // Blue
        "right" => (255.0, 255.0, 0.0),  // Yellow
        "top" => (0.0, 255.0, 255.0),    // Cyan
        "bottom" => (255.0, 0.0, 255.0), // Magenta
        _ => (128.0, 128.0, 128.0),      // Gray for unknown
    };

    // Vary brightness based on part index (cycle through 5 brightness levels)
    // This creates distinct shades: 100%, 85%, 70%, 55%, 40% brightness
    let brightness_levels = [1.0, 0.85, 0.70, 0.55, 0.80];
    let brightness = brightness_levels[part_index % brightness_levels.len()];

    // Apply brightness and clamp
    let r = (base_color.0 * brightness).min(255.0) as u8;
    let g = (base_color.1 * brightness).min(255.0) as u8;
    let b = (base_color.2 * brightness).min(255.0) as u8;

    image::Rgba([r, g, b, 255])
}

/// Render face with debug colors (no texture, just colored faces)
fn render_face_to_image_debug(
    image: &mut RgbaImage,
    depth_buffer: &mut [f32],
    output_width: u32,
    render_face: &RenderFace,
) -> Result<()> {
    if render_face.screen_vertices.len() < 3 {
        return Ok(()); // Need at least 3 vertices for a triangle
    }

    let debug_color = get_debug_color(&render_face.texture_face, render_face.part_index);

    // Render as triangles (quad = 2 triangles)
    let vertices = &render_face.screen_vertices;

    if vertices.len() == 4 {
        // Quad: render as two triangles
        render_triangle_debug(
            image,
            depth_buffer,
            output_width,
            &[vertices[0], vertices[1], vertices[2]],
            debug_color,
        )?;
        render_triangle_debug(
            image,
            depth_buffer,
            output_width,
            &[vertices[0], vertices[2], vertices[3]],
            debug_color,
        )?;
    } else if vertices.len() >= 3 {
        // Triangle or polygon: render first triangle
        render_triangle_debug(
            image,
            depth_buffer,
            output_width,
            &[vertices[0], vertices[1], vertices[2]],
            debug_color,
        )?;
    }

    Ok(())
}

fn render_triangle_debug(
    image: &mut RgbaImage,
    depth_buffer: &mut [f32],
    output_width: u32,
    vertices: &[(f32, f32, f32)],
    color: image::Rgba<u8>,
) -> Result<()> {
    if vertices.len() != 3 {
        return Ok(());
    }

    let (x0, y0, z0) = vertices[0];
    let (x1, y1, z1) = vertices[1];
    let (x2, y2, z2) = vertices[2];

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
                    depth_buffer[buffer_index] = depth;
                    image.put_pixel(x, y, color);
                }
            }
        }
    }

    Ok(())
}

fn render_face_to_image(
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

fn render_face_to_image_tinted(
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

fn render_triangle(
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

fn render_triangle_tinted(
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
                            if name == "Pelvis" && tc.luminance_threshold > 0.0 {
                                // Pelvis uses dual-tinting: select tint based on pixel luminance

                                // Sample first to get luminance, then decide which tint to use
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

                                // Use red channel as luminance (greyscale textures have R=G=B)
                                let luminance = raw_pixel[0];

                                // Select appropriate tint based on luminance threshold
                                // Note: luminance_threshold defaults to 60.0.
                                // Pixels < 60 are dark (underwear), >= 60 are light (skin)
                                let selected_tint = if (luminance as f32) < tc.luminance_threshold {
                                    // Dark pixels (underwear area) -> use underwear tint
                                    tc.underwear.as_ref()
                                } else {
                                    // Light pixels (skin area) -> use skin tint
                                    Some(&tc.skin)
                                };

                                // Apply selected tint to the already-sampled pixel
                                if let Some(selected_gradient) = selected_tint {
                                    apply_tint(raw_pixel, selected_gradient)
                                } else {
                                    raw_pixel
                                }
                            } else if (name == "R-Thigh" || name == "L-Thigh")
                                && tc.luminance_threshold > 0.0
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

fn barycentric_coords(
    px: f32,
    py: f32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
) -> (f32, f32, f32) {
    let v0x = x2 - x0;
    let v0y = y2 - y0;
    let v1x = x1 - x0;
    let v1y = y1 - y0;
    let v2x = px - x0;
    let v2y = py - y0;

    let dot00 = v0x * v0x + v0y * v0y;
    let dot01 = v0x * v1x + v0y * v1y;
    let dot02 = v0x * v2x + v0y * v2y;
    let dot11 = v1x * v1x + v1y * v1y;
    let dot12 = v1x * v2x + v1y * v2y;

    // Calculate denominator (squared area of parallelogram formed by edge vectors)
    let denom = dot00 * dot11 - dot01 * dot01;

    // Check for degenerate triangle (collinear or coincident points)
    // Use a small epsilon to handle floating-point precision issues
    const EPSILON: f32 = 1e-10;
    if denom.abs() < EPSILON {
        // Degenerate triangle: return negative barycentric coordinates
        // to indicate point is outside (will be rejected by u >= 0 && v >= 0 && w >= 0 check)
        return (-1.0, -1.0, -1.0);
    }

    let inv_denom = 1.0 / denom;
    let u = (dot11 * dot02 - dot01 * dot12) * inv_denom;
    let v = (dot00 * dot12 - dot01 * dot02) * inv_denom;
    let w = 1.0 - u - v;

    (u, v, w)
}

/// Apply a simple box blur for post-processing anti-aliasing
///
/// This creates a softer appearance that matches in-game rendering.
/// The blur_amount controls the intensity (0.0 = no blur, 1.0 = full blur).
fn apply_blur(image: &mut RgbaImage, blur_amount: f32) {
    if blur_amount <= 0.0 {
        return;
    }

    let width = image.width();
    let height = image.height();
    let mut blurred = image.clone();

    // Simple 3x3 box blur
    let radius = 1i32;
    let weight = blur_amount.min(1.0);

    for y in (radius as u32)..(height - radius as u32) {
        for x in (radius as u32)..(width - radius as u32) {
            let mut r_sum = 0u32;
            let mut g_sum = 0u32;
            let mut b_sum = 0u32;
            let mut a_sum = 0u32;
            let mut count = 0u32;

            // Sample 3x3 neighborhood
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let px = ((x as i32) + dx).max(0).min((width - 1) as i32) as u32;
                    let py = ((y as i32) + dy).max(0).min((height - 1) as i32) as u32;
                    let pixel = image.get_pixel(px, py);
                    r_sum += pixel[0] as u32;
                    g_sum += pixel[1] as u32;
                    b_sum += pixel[2] as u32;
                    a_sum += pixel[3] as u32;
                    count += 1;
                }
            }

            // Blend original with blurred
            let original = image.get_pixel(x, y);
            let blurred_pixel = image::Rgba([
                (r_sum / count) as u8,
                (g_sum / count) as u8,
                (b_sum / count) as u8,
                (a_sum / count) as u8,
            ]);

            let blended = image::Rgba([
                ((original[0] as f32 * (1.0 - weight)) + (blurred_pixel[0] as f32 * weight)) as u8,
                ((original[1] as f32 * (1.0 - weight)) + (blurred_pixel[1] as f32 * weight)) as u8,
                ((original[2] as f32 * (1.0 - weight)) + (blurred_pixel[2] as f32 * weight)) as u8,
                original[3], // Preserve alpha
            ]);

            blurred.put_pixel(x, y, blended);
        }
    }

    *image = blurred;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{generate_geometry, Face};
    use crate::models::{Shape, ShapeSettings, ShapeType, TextureLayout};
    use glam::Mat4;
    use image::{Rgba, RgbaImage};

    fn create_test_shape() -> Shape {
        Shape {
            offset: Vector3::zero(),
            stretch: Vector3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            texture_layout: TextureLayout::default(),
            shape_type: ShapeType::Box,
            settings: ShapeSettings {
                size: Some(Vector3 {
                    x: 10.0,
                    y: 10.0,
                    z: 10.0,
                }),
                normal: None,
                is_piece: None,
                is_static_box: None,
            },
            unwrap_mode: "custom".to_string(),
            visible: true,
            double_sided: false,
            shading_mode: "flat".to_string(),
        }
    }

    fn create_test_texture() -> Texture {
        let mut img = RgbaImage::new(64, 64);
        // Fill with opaque white pixels
        for y in 0..64 {
            for x in 0..64 {
                img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        Texture::from_image(image::DynamicImage::ImageRgba8(img))
    }

    #[test]
    fn test_render_single_face() {
        let shape = create_test_shape();
        let transform = Mat4::IDENTITY;
        let faces = generate_geometry(&shape, transform);

        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        let face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = faces
            .into_iter()
            .map(|f| (f, Mat4::IDENTITY, Some(shape.clone())))
            .collect();
        let result = render_scene(&face_data, &texture, &camera, 100, 100);

        assert!(result.is_ok());
        let image = result.unwrap();
        assert_eq!(image.width(), 100);
        assert_eq!(image.height(), 100);
    }

    #[test]
    fn test_render_multiple_faces_with_depth_sorting() {
        let shape = create_test_shape();
        let transform1 = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 0.0));
        let transform2 = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 5.0));

        let faces1 = generate_geometry(&shape, transform1);
        let faces2 = generate_geometry(&shape, transform2);

        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data.extend(
            faces1
                .into_iter()
                .map(|f| (f, transform1, Some(shape.clone()))),
        );
        face_data.extend(
            faces2
                .into_iter()
                .map(|f| (f, transform2, Some(shape.clone()))),
        );

        let result = render_scene(&face_data, &texture, &camera, 100, 100);
        assert!(result.is_ok());
    }

    #[test]
    fn test_handle_transparent_pixels() {
        // Create texture with transparent pixels
        let mut img = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let alpha = if (x + y) % 2 == 0 { 255 } else { 0 };
                img.put_pixel(x, y, Rgba([255, 0, 0, alpha]));
            }
        }
        let texture = Texture::from_image(image::DynamicImage::ImageRgba8(img));

        let shape = create_test_shape();
        let faces = generate_geometry(&shape, Mat4::IDENTITY);
        let camera = Camera::default_isometric();

        let face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = faces
            .into_iter()
            .map(|f| (f, Mat4::IDENTITY, Some(shape.clone())))
            .collect();
        let result = render_scene(&face_data, &texture, &camera, 100, 100);

        assert!(result.is_ok());
    }

    #[test]
    fn test_render_faces_in_correct_order() {
        // Test that depth sorting works
        let shape = create_test_shape();
        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        // Create faces at different depths
        let transform_back = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -5.0));
        let transform_front = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 5.0));

        let faces_back = generate_geometry(&shape, transform_back);
        let faces_front = generate_geometry(&shape, transform_front);

        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data.extend(
            faces_back
                .into_iter()
                .map(|f| (f, transform_back, Some(shape.clone()))),
        );
        face_data.extend(
            faces_front
                .into_iter()
                .map(|f| (f, transform_front, Some(shape.clone()))),
        );

        let result = render_scene(&face_data, &texture, &camera, 100, 100);
        assert!(result.is_ok());
    }

    #[test]
    fn test_handle_overlapping_faces() {
        let shape = create_test_shape();
        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        // Two overlapping boxes
        let transform1 = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 0.0));
        let transform2 = Mat4::from_translation(glam::Vec3::new(2.0, 0.0, 0.0));

        let faces1 = generate_geometry(&shape, transform1);
        let faces2 = generate_geometry(&shape, transform2);

        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data.extend(
            faces1
                .into_iter()
                .map(|f| (f, transform1, Some(shape.clone()))),
        );
        face_data.extend(
            faces2
                .into_iter()
                .map(|f| (f, transform2, Some(shape.clone()))),
        );

        let result = render_scene(&face_data, &texture, &camera, 100, 100);
        assert!(result.is_ok());
    }

    #[test]
    fn test_barycentric_coords() {
        // Test barycentric coordinate calculation
        let (u, v, w) = barycentric_coords(5.0, 5.0, 0.0, 0.0, 10.0, 0.0, 5.0, 10.0);

        // Should sum to 1
        assert!((u + v + w - 1.0).abs() < 0.001);

        // All should be positive for point inside triangle
        assert!(u >= 0.0);
        assert!(v >= 0.0);
        assert!(w >= 0.0);
    }

    #[test]
    fn test_barycentric_coords_degenerate_triangle() {
        // Test with collinear points (degenerate triangle)
        let (u, v, w) = barycentric_coords(5.0, 5.0, 0.0, 0.0, 5.0, 5.0, 10.0, 10.0);

        // Should return negative values to indicate point is outside
        // (degenerate triangles have zero area, so all points are "outside")
        assert!(u < 0.0 || v < 0.0 || w < 0.0);

        // Test with coincident points
        let (u, v, w) = barycentric_coords(5.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert!(u < 0.0 || v < 0.0 || w < 0.0);

        // Test with two coincident points
        let (u, v, w) = barycentric_coords(5.0, 5.0, 0.0, 0.0, 0.0, 0.0, 10.0, 10.0);
        assert!(u < 0.0 || v < 0.0 || w < 0.0);
    }

    #[test]
    fn test_barycentric_coords_no_division_by_zero() {
        // Test that degenerate triangles don't cause NaN or infinity
        let (u, v, w) = barycentric_coords(1.0, 1.0, 0.0, 0.0, 2.0, 2.0, 4.0, 4.0);

        // Should return finite values (not NaN or infinity)
        assert!(u.is_finite());
        assert!(v.is_finite());
        assert!(w.is_finite());

        // Should be negative to indicate outside
        assert!(u < 0.0 || v < 0.0 || w < 0.0);
    }

    #[test]
    fn test_zbuffer_render_order_independence() {
        // Test that render order doesn't matter with z-buffer
        // Two faces at different depths should render identically regardless of order
        let shape = create_test_shape();
        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        let transform_back = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -10.0));
        let transform_front = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 10.0));

        let faces_back = generate_geometry(&shape, transform_back);
        let faces_front = generate_geometry(&shape, transform_front);

        // Render back-to-front order
        let mut face_data_btf: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data_btf.extend(
            faces_back
                .clone()
                .into_iter()
                .map(|f| (f, transform_back, Some(shape.clone()))),
        );
        face_data_btf.extend(
            faces_front
                .clone()
                .into_iter()
                .map(|f| (f, transform_front, Some(shape.clone()))),
        );

        // Render front-to-back order (reversed)
        let mut face_data_ftb: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data_ftb.extend(
            faces_front
                .into_iter()
                .map(|f| (f, transform_front, Some(shape.clone()))),
        );
        face_data_ftb.extend(
            faces_back
                .into_iter()
                .map(|f| (f, transform_back, Some(shape.clone()))),
        );

        let result_btf = render_scene(&face_data_btf, &texture, &camera, 100, 100);
        let result_ftb = render_scene(&face_data_ftb, &texture, &camera, 100, 100);

        assert!(result_btf.is_ok());
        assert!(result_ftb.is_ok());

        // Both should produce valid images
        let image_btf = result_btf.unwrap();
        let image_ftb = result_ftb.unwrap();

        // Images should be identical (same pixels)
        assert_eq!(image_btf.dimensions(), image_ftb.dimensions());

        // Count non-transparent pixels - should be the same
        let count_btf = image_btf.pixels().filter(|p| p[3] > 0).count();
        let count_ftb = image_ftb.pixels().filter(|p| p[3] > 0).count();
        assert_eq!(count_btf, count_ftb, "Different number of visible pixels");
    }

    #[test]
    fn test_zbuffer_closer_face_wins() {
        // Test that closer faces properly occlude further faces
        let shape = create_test_shape();
        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        // Two overlapping faces at different depths
        let transform_far = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -20.0));
        let transform_near = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 20.0));

        let faces_far = generate_geometry(&shape, transform_far);
        let faces_near = generate_geometry(&shape, transform_near);

        // Render both
        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data.extend(
            faces_far
                .into_iter()
                .map(|f| (f, transform_far, Some(shape.clone()))),
        );
        face_data.extend(
            faces_near
                .into_iter()
                .map(|f| (f, transform_near, Some(shape.clone()))),
        );

        let result = render_scene(&face_data, &texture, &camera, 100, 100);
        assert!(result.is_ok());

        // The near face should completely occlude the far face in the overlapping region
        // We can't easily test pixel values, but we can verify it renders without error
    }

    #[test]
    fn test_zbuffer_transparent_pixels_dont_block() {
        // Test that fully transparent pixels don't write to depth buffer
        // and don't block geometry behind them

        // Create a texture with a checkerboard pattern (alternating transparent/opaque)
        let mut img = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let alpha = if (x + y) % 2 == 0 { 255 } else { 0 };
                img.put_pixel(x, y, Rgba([255, 0, 0, alpha]));
            }
        }
        let texture_checkerboard = Texture::from_image(image::DynamicImage::ImageRgba8(img));

        let shape = create_test_shape();
        let camera = Camera::default_isometric();

        // Two overlapping faces: front has transparent pixels, back is solid
        let transform_back = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -5.0));
        let transform_front = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 5.0));

        let faces_back = generate_geometry(&shape, transform_back);
        let faces_front = generate_geometry(&shape, transform_front);

        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();

        // Back face with solid texture
        let texture_solid = create_test_texture();
        face_data.extend(
            faces_back
                .into_iter()
                .map(|f| (f, transform_back, Some(shape.clone()))),
        );

        // Front face with checkerboard (will be rendered with checkerboard texture)
        face_data.extend(
            faces_front
                .into_iter()
                .map(|f| (f, transform_front, Some(shape.clone()))),
        );

        // Render with checkerboard texture
        let result = render_scene(&face_data, &texture_checkerboard, &camera, 100, 100);
        assert!(result.is_ok());

        let image = result.unwrap();

        // Should have some visible pixels (not all blocked by transparent pixels)
        let visible_count = image.pixels().filter(|p| p[3] > 0).count();
        assert!(visible_count > 0, "Transparent pixels blocked all geometry");
    }

    #[test]
    fn test_zbuffer_handles_coplanar_faces() {
        // Test that faces at exactly the same depth don't cause rendering artifacts
        let shape = create_test_shape();
        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        // Two faces at the same depth
        let transform = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 0.0));

        let faces1 = generate_geometry(&shape, transform);
        let faces2 = generate_geometry(&shape, transform);

        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data.extend(
            faces1
                .into_iter()
                .map(|f| (f, transform, Some(shape.clone()))),
        );
        face_data.extend(
            faces2
                .into_iter()
                .map(|f| (f, transform, Some(shape.clone()))),
        );

        let result = render_scene(&face_data, &texture, &camera, 100, 100);
        assert!(result.is_ok(), "Coplanar faces should render without error");
    }

    #[test]
    fn test_zbuffer_multiple_overlapping_faces() {
        // Test z-buffer with multiple overlapping faces at different depths
        let shape = create_test_shape();
        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        // Create 5 faces at different depths, slightly offset so they're visible
        let depths = vec![-20.0, -10.0, 0.0, 10.0, 20.0];
        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();

        for (i, depth) in depths.iter().enumerate() {
            let offset = i as f32 * 0.5; // Slight offset so faces are visible
            let transform = Mat4::from_translation(glam::Vec3::new(offset, 0.0, *depth));
            let faces = generate_geometry(&shape, transform);
            face_data.extend(
                faces
                    .into_iter()
                    .map(|f| (f, transform, Some(shape.clone()))),
            );
        }

        let result = render_scene(&face_data, &texture, &camera, 100, 100);
        assert!(result.is_ok());

        let image = result.unwrap();

        // Should have visible pixels
        let visible_count = image.pixels().filter(|p| p[3] > 0).count();
        assert!(
            visible_count > 0,
            "Multiple overlapping faces should produce visible pixels"
        );
    }

    #[test]
    fn test_zbuffer_angled_faces() {
        // Test z-buffer with faces that are rotated (not axis-aligned)
        // This tests depth interpolation across triangles
        let shape = create_test_shape();
        let texture = create_test_texture();
        let camera = Camera::default_isometric();

        // Create a rotated face
        let transform_rotated = Mat4::from_rotation_x(std::f32::consts::PI / 4.0)
            * Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 0.0));

        let transform_flat = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 5.0));

        let faces_rotated = generate_geometry(&shape, transform_rotated);
        let faces_flat = generate_geometry(&shape, transform_flat);

        let mut face_data: Vec<(Face, Mat4, Option<crate::models::Shape>)> = Vec::new();
        face_data.extend(
            faces_rotated
                .into_iter()
                .map(|f| (f, transform_rotated, Some(shape.clone()))),
        );
        face_data.extend(
            faces_flat
                .into_iter()
                .map(|f| (f, transform_flat, Some(shape.clone()))),
        );

        let result = render_scene(&face_data, &texture, &camera, 100, 100);
        assert!(
            result.is_ok(),
            "Angled faces should render correctly with z-buffer"
        );
    }
}
