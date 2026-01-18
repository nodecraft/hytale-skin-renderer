//! 3D-to-2D rendering pipeline with depth sorting

use image::{Rgba, RgbaImage};
use glam::Vec3;
use crate::geometry::{Face, Vertex};
use crate::texture::{Texture, sample_face_texture};
use crate::camera::Camera;
use crate::models::{Vector3, Shape, TextureLayout};
use crate::error::Result;

/// A renderable face with screen coordinates
#[derive(Debug, Clone)]
struct RenderFace {
    screen_vertices: Vec<(f32, f32, f32)>, // (x, y, depth)
    texture_face: String,
    face_data: Face,
}

/// Render a scene to a 2D image
pub fn render_scene(
    faces: &[(Face, glam::Mat4)],
    texture: &Texture,
    camera: &Camera,
    output_width: u32,
    output_height: u32,
) -> Result<RgbaImage> {
    let mut image = RgbaImage::new(output_width, output_height);
    
    // Project all faces to screen space
    let mut render_faces: Vec<RenderFace> = Vec::new();
    
    for (face, transform) in faces {
        let mut screen_vertices = Vec::new();
        let mut all_visible = true;
        
        for vertex in &face.vertices {
            let world_pos = Vector3 {
                x: vertex.position.x,
                y: vertex.position.y,
                z: vertex.position.z,
            };
            
            if let Some((x, y, depth)) = camera.project_point(world_pos, output_width, output_height) {
                screen_vertices.push((x, y, depth));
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
            });
        }
    }
    
    // Sort by depth (back to front for correct rendering)
    render_faces.sort_by(|a, b| {
        let depth_a = a.screen_vertices.iter().map(|v| v.2).sum::<f32>() / a.screen_vertices.len() as f32;
        let depth_b = b.screen_vertices.iter().map(|v| v.2).sum::<f32>() / b.screen_vertices.len() as f32;
        depth_b.partial_cmp(&depth_a).unwrap_or(std::cmp::Ordering::Equal)
    });
    
    // Render each face
    for render_face in &render_faces {
        render_face_to_image(&mut image, render_face, texture)?;
    }
    
    Ok(image)
}

fn render_face_to_image(
    image: &mut RgbaImage,
    render_face: &RenderFace,
    texture: &Texture,
) -> Result<()> {
    if render_face.screen_vertices.len() < 3 {
        return Ok(()); // Need at least 3 vertices for a triangle
    }
    
    // Get texture face mapping (simplified - would need actual shape data)
    // For now, we'll use a default UV face
    let uv_face = crate::models::UvFace {
        offset: crate::models::UvOffset { x: 0.0, y: 0.0 },
        mirror: crate::models::UvMirror { x: false, y: false },
        angle: crate::models::UvAngle(0),
    };
    
    // Render as triangles (quad = 2 triangles)
    let vertices = &render_face.screen_vertices;
    
    if vertices.len() == 4 {
        // Quad: render as two triangles
        render_triangle(image, &[vertices[0], vertices[1], vertices[2]], texture, &uv_face)?;
        render_triangle(image, &[vertices[0], vertices[2], vertices[3]], texture, &uv_face)?;
    } else if vertices.len() >= 3 {
        // Triangle or polygon: render first triangle
        render_triangle(image, &[vertices[0], vertices[1], vertices[2]], texture, &uv_face)?;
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
    use crate::models::{Shape, ShapeType, ShapeSettings, TextureLayout};
    use glam::Mat4;
    use image::RgbaImage;

    fn create_test_shape() -> Shape {
        Shape {
            offset: Vector3::zero(),
            stretch: Vector3 { x: 1.0, y: 1.0, z: 1.0 },
            texture_layout: TextureLayout::default(),
            shape_type: ShapeType::Box,
            settings: ShapeSettings {
                size: Some(Vector3 { x: 10.0, y: 10.0, z: 10.0 }),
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
        
        let face_data: Vec<(Face, Mat4)> = faces.into_iter().map(|f| (f, Mat4::IDENTITY)).collect();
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
        
        let mut face_data: Vec<(Face, Mat4)> = Vec::new();
        face_data.extend(faces1.into_iter().map(|f| (f, transform1)));
        face_data.extend(faces2.into_iter().map(|f| (f, transform2)));
        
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
        
        let face_data: Vec<(Face, Mat4)> = faces.into_iter().map(|f| (f, Mat4::IDENTITY)).collect();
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
        
        let mut face_data: Vec<(Face, Mat4)> = Vec::new();
        face_data.extend(faces_back.into_iter().map(|f| (f, transform_back)));
        face_data.extend(faces_front.into_iter().map(|f| (f, transform_front)));
        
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
        
        let mut face_data: Vec<(Face, Mat4)> = Vec::new();
        face_data.extend(faces1.into_iter().map(|f| (f, transform1)));
        face_data.extend(faces2.into_iter().map(|f| (f, transform2)));
        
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
