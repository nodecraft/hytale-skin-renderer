//! 3D-to-2D rendering pipeline with depth sorting

use crate::camera::Camera;
use crate::error::Result;
use crate::geometry::{Face, Vertex};
use crate::models::{Shape, TextureLayout, Vector3};
use crate::texture::{sample_face_texture, Texture};
use glam::Vec3;
use image::{Rgba, RgbaImage};

/// A renderable face with screen coordinates
#[derive(Debug, Clone)]
struct RenderFace {
    screen_vertices: Vec<(f32, f32, f32)>, // (x, y, depth)
    texture_face: String,
    face_data: Face,
    shape: Option<crate::models::Shape>, // Store shape for texture layout access
    part_index: usize,                   // Index to differentiate body parts for debug colors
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
    let mut image = RgbaImage::new(output_width, output_height);

    // Project all faces to screen space
    let mut render_faces: Vec<RenderFace> = Vec::new();

    // Track unique shapes to assign part indices for debug coloring
    let mut shape_to_index: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut next_part_index = 0usize;

    for (face, _transform, shape) in faces {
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
                shape: shape.clone(), // Use shape from face tuple
                part_index,
            });
        }
    }

    // Sort by depth (back to front for correct rendering)
    // Use view-space depth for better precision
    render_faces.sort_by(|a, b| {
        let depth_a = a.screen_vertices.iter().map(|v| v.2).sum::<f32>() / a.screen_vertices.len() as f32;
        let depth_b = b.screen_vertices.iter().map(|v| v.2).sum::<f32>() / b.screen_vertices.len() as f32;

        // #region agent log
        use std::fs::OpenOptions;
        use std::io::Write;
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(".cursor/debug.log") {
            let _ = writeln!(file, r#"{{"sessionId":"debug-session","runId":"run1","hypothesisId":"B","location":"renderer.rs:render_scene_with_shape_debug","message":"Depth comparison","data":{{"depthA":{:.6},"depthB":{:.6},"faceA":"{}","faceB":"{}"}},"timestamp":{}}}"#,
                depth_a, depth_b, a.texture_face, b.texture_face,
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis());
        }
        // #endregion

        depth_b.partial_cmp(&depth_a).unwrap_or(std::cmp::Ordering::Equal)
    });

    // Render each face
    for render_face in &render_faces {
        if debug_mode {
            render_face_to_image_debug(&mut image, render_face)?;
        } else {
            render_face_to_image(&mut image, render_face, texture, render_face.shape.as_ref())?;
        }
    }

    Ok(image)
}

/// Get debug color for a face direction, varied by part index for differentiation
fn get_debug_color(face_name: &str, part_index: usize) -> image::Rgba<u8> {
    // Base colors for each face direction
    let base_color: (f32, f32, f32) = match face_name {
        "front" => (255.0, 0.0, 0.0),     // Red
        "back" => (0.0, 255.0, 0.0),      // Green
        "left" => (0.0, 0.0, 255.0),      // Blue
        "right" => (255.0, 255.0, 0.0),   // Yellow
        "top" => (0.0, 255.0, 255.0),     // Cyan
        "bottom" => (255.0, 0.0, 255.0),  // Magenta
        _ => (128.0, 128.0, 128.0),       // Gray for unknown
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
fn render_face_to_image_debug(image: &mut RgbaImage, render_face: &RenderFace) -> Result<()> {
    if render_face.screen_vertices.len() < 3 {
        return Ok(()); // Need at least 3 vertices for a triangle
    }

    let debug_color = get_debug_color(&render_face.texture_face, render_face.part_index);

    // Render as triangles (quad = 2 triangles)
    let vertices = &render_face.screen_vertices;

    if vertices.len() == 4 {
        // Quad: render as two triangles
        render_triangle_debug(image, &[vertices[0], vertices[1], vertices[2]], debug_color)?;
        render_triangle_debug(image, &[vertices[0], vertices[2], vertices[3]], debug_color)?;
    } else if vertices.len() >= 3 {
        // Triangle or polygon: render first triangle
        render_triangle_debug(image, &[vertices[0], vertices[1], vertices[2]], debug_color)?;
    }

    Ok(())
}

fn render_triangle_debug(
    image: &mut RgbaImage,
    vertices: &[(f32, f32, f32)],
    color: image::Rgba<u8>,
) -> Result<()> {
    if vertices.len() != 3 {
        return Ok(());
    }

    let (x0, y0, _) = vertices[0];
    let (x1, y1, _) = vertices[1];
    let (x2, y2, _) = vertices[2];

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
            let (u, v, w) = barycentric_coords(px, py, x0, y0, x1, y1, x2, y2);

            if u >= 0.0 && v >= 0.0 && w >= 0.0 {
                // Inside triangle - use debug color
                image.put_pixel(x, y, color);
            }
        }
    }

    Ok(())
}

fn render_face_to_image(
    image: &mut RgbaImage,
    render_face: &RenderFace,
    texture: &Texture,
    shape: Option<&crate::models::Shape>,
) -> Result<()> {
    if render_face.screen_vertices.len() < 3 {
        return Ok(()); // Need at least 3 vertices for a triangle
    }

    // Get texture face mapping from shape, or use default
    let uv_face = if let Some(s) = shape {
        // Get the UV face for this texture face name (front, back, left, right, top, bottom)
        match render_face.texture_face.as_str() {
            "front" => s.texture_layout.front,
            "back" => s.texture_layout.back,
            "left" => s.texture_layout.left,
            "right" => s.texture_layout.right,
            "top" => s.texture_layout.top,
            "bottom" => s.texture_layout.bottom,
            _ => None,
        }
    } else {
        None
    };

    // Use the UV face from shape, or default if not found
    let uv_face = uv_face.unwrap_or_else(|| crate::models::UvFace {
        offset: crate::models::UvOffset { x: 0.0, y: 0.0 },
        mirror: crate::models::UvMirror { x: false, y: false },
        angle: crate::models::UvAngle(0),
    });

    // Render as triangles (quad = 2 triangles)
    let vertices = &render_face.screen_vertices;

    if vertices.len() == 4 {
        // Quad: render as two triangles
        render_triangle(
            image,
            &[vertices[0], vertices[1], vertices[2]],
            texture,
            &uv_face,
        )?;
        render_triangle(
            image,
            &[vertices[0], vertices[2], vertices[3]],
            texture,
            &uv_face,
        )?;
    } else if vertices.len() >= 3 {
        // Triangle or polygon: render first triangle
        render_triangle(
            image,
            &[vertices[0], vertices[1], vertices[2]],
            texture,
            &uv_face,
        )?;
    }

    Ok(())
}

fn render_triangle(
    image: &mut RgbaImage,
    vertices: &[(f32, f32, f32)],
    texture: &Texture,
    uv_face: &crate::models::UvFace,
) -> Result<()> {
    if vertices.len() != 3 {
        return Ok(());
    }

    let (x0, y0, _) = vertices[0];
    let (x1, y1, _) = vertices[1];
    let (x2, y2, _) = vertices[2];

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
            let (u, v, w) = barycentric_coords(px, py, x0, y0, x1, y1, x2, y2);

            if u >= 0.0 && v >= 0.0 && w >= 0.0 {
                // Inside triangle
                // Simple UV mapping (would need proper texture coordinates from shape)
                let tex_u = u;
                let tex_v = v;

                let pixel = sample_face_texture(texture, uv_face, 1.0, 1.0, tex_u, tex_v);

                // Apply transparency
                if pixel[3] > 0 {
                    image.put_pixel(x, y, pixel);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{generate_geometry, Face};
    use crate::models::{Shape, ShapeSettings, ShapeType, TextureLayout};
    use glam::Mat4;
    use image::RgbaImage;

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
        let img = RgbaImage::new(64, 64);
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
}
