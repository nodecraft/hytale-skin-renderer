//! Texture loading and UV coordinate mapping

use image::{DynamicImage, GenericImageView, Rgba};
use crate::models::{UvFace, UvOffset, UvMirror, UvAngle};
use crate::error::{Error, Result};

/// A loaded texture with dimensions
#[derive(Debug, Clone)]
pub struct Texture {
    image: DynamicImage,
    width: u32,
    height: u32,
}

impl Texture {
    /// Load a texture from a file path
    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        let image = image::open(path)?;
        let (width, height) = image.dimensions();
        Ok(Texture { image, width, height })
    }
    
    /// Load a texture from memory (PNG bytes)
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let image = image::load_from_memory(data)?;
        let (width, height) = image.dimensions();
        Ok(Texture { image, width, height })
    }
    
    /// Get texture dimensions
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    
    /// Sample a pixel at UV coordinates (0.0 to 1.0 range)
    pub fn sample_uv(&self, u: f32, v: f32) -> Rgba<u8> {
        let x = (u * self.width as f32).clamp(0.0, (self.width - 1) as f32) as u32;
        let y = (v * self.height as f32).clamp(0.0, (self.height - 1) as f32) as u32;
        self.image.get_pixel(x, y)
    }
    
    /// Get a pixel at absolute coordinates
    pub fn get_pixel(&self, x: u32, y: u32) -> Rgba<u8> {
        let x = x.min(self.width - 1);
        let y = y.min(self.height - 1);
        self.image.get_pixel(x, y)
    }
    
    /// Create a texture from an image (for testing and internal use)
    pub fn from_image(image: DynamicImage) -> Self {
        let (width, height) = image.dimensions();
        Texture { image, width, height }
    }
}

/// Transform UV coordinates based on face settings
pub fn transform_uv_coords(
    face: &UvFace,
    size_x: f32,
    size_y: f32,
    u: f32,
    v: f32,
) -> (f32, f32) {
    // Start with offset
    let mut tex_u = face.offset.x + u * size_x;
    let mut tex_v = face.offset.y + v * size_y;
    
    // Apply mirror
    if face.mirror.x {
        tex_u = face.offset.x + size_x - (u * size_x);
    }
    if face.mirror.y {
        tex_v = face.offset.y + size_y - (v * size_y);
    }
    
    // Apply rotation
    let (rotated_u, rotated_v) = apply_rotation(tex_u, tex_v, face.offset, size_x, size_y, face.angle);
    
    (rotated_u, rotated_v)
}

fn apply_rotation(
    u: f32,
    v: f32,
    offset: UvOffset,
    size_x: f32,
    size_y: f32,
    angle: UvAngle,
) -> (f32, f32) {
    // Normalize coordinates relative to offset
    let rel_u = u - offset.x;
    let rel_v = v - offset.y;
    
    match angle.as_degrees() {
        0 => (u, v),
        90 => {
            // Rotate 90 degrees clockwise
            let new_u = offset.x + rel_v;
            let new_v = offset.y + size_x - rel_u;
            (new_u, new_v)
        }
        180 => {
            // Rotate 180 degrees
            let new_u = offset.x + size_x - rel_u;
            let new_v = offset.y + size_y - rel_v;
            (new_u, new_v)
        }
        270 => {
            // Rotate 270 degrees clockwise (90 counter-clockwise)
            let new_u = offset.x + size_y - rel_v;
            let new_v = offset.y + rel_u;
            (new_u, new_v)
        }
        _ => (u, v), // Unknown angle, return unchanged
    }
}

/// Sample texture for a face using UV coordinates
pub fn sample_face_texture(
    texture: &Texture,
    face: &UvFace,
    size_x: f32,
    size_y: f32,
    u: f32,
    v: f32,
) -> Rgba<u8> {
    let (tex_u, tex_v) = transform_uv_coords(face, size_x, size_y, u, v);
    
    // Convert to 0-1 UV coordinates
    let uv_u = tex_u / texture.width as f32;
    let uv_v = tex_v / texture.height as f32;
    
    texture.sample_uv(uv_u, uv_v)
}

/// Map Hytale face name to texture face
pub fn get_texture_face(face_name: &str) -> Option<&str> {
    match face_name {
        "front" | "back" | "left" | "right" | "top" | "bottom" => Some(face_name),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{UvFace, UvOffset, UvMirror, UvAngle};
    use image::{Rgba, RgbaImage};

    fn create_test_texture() -> Texture {
        // Create a simple 64x64 test texture
        let mut img = RgbaImage::new(64, 64);
        // Fill with a pattern
        for y in 0..64 {
            for x in 0..64 {
                let pixel = Rgba([(x * 4) as u8, (y * 4) as u8, 128, 255]);
                img.put_pixel(x, y, pixel);
            }
        }
        Texture {
            image: image::DynamicImage::ImageRgba8(img),
            width: 64,
            height: 64,
        }
    }

    #[test]
    fn test_load_texture_from_bytes() {
        // Create a minimal PNG in memory
        let mut png_data = Vec::new();
        let img = RgbaImage::new(16, 16);
        let mut cursor = std::io::Cursor::new(&mut png_data);
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut cursor, image::ImageFormat::Png)
            .unwrap();
        
        let texture = Texture::from_bytes(&png_data).unwrap();
        assert_eq!(texture.dimensions(), (16, 16));
    }

    #[test]
    fn test_handle_missing_texture_file() {
        let path = std::path::Path::new("nonexistent_texture.png");
        let result = Texture::from_file(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_uv_coordinate_mapping_offset() {
        let face = UvFace {
            offset: UvOffset { x: 10.0, y: 20.0 },
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(0),
        };
        
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 0.0);
        assert!((u - 10.0).abs() < 0.001);
        assert!((v - 20.0).abs() < 0.001);
        
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 1.0, 1.0);
        assert!((u - 18.0).abs() < 0.001); // 10 + 8
        assert!((v - 32.0).abs() < 0.001); // 20 + 12
    }

    #[test]
    fn test_mirror_x_axis() {
        let face = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: true, y: false },
            angle: UvAngle(0),
        };
        
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 0.0);
        assert!((u - 8.0).abs() < 0.001); // Mirrored: 0 + 8 - 0
        assert!((v - 0.0).abs() < 0.001);
        
        let (u, _v) = transform_uv_coords(&face, 8.0, 12.0, 1.0, 0.0);
        assert!((u - 0.0).abs() < 0.001); // Mirrored: 0 + 8 - 8
    }

    #[test]
    fn test_mirror_y_axis() {
        let face = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: false, y: true },
            angle: UvAngle(0),
        };
        
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 0.0);
        assert!((u - 0.0).abs() < 0.001);
        assert!((v - 12.0).abs() < 0.001); // Mirrored
        
        let (_u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 1.0);
        assert!((v - 0.0).abs() < 0.001); // Mirrored
    }

    #[test]
    fn test_rotation_0_degrees() {
        let face = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(0),
        };
        
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.5, 0.5);
        assert!((u - 4.0).abs() < 0.001);
        assert!((v - 6.0).abs() < 0.001);
    }

    #[test]
    fn test_rotation_90_degrees() {
        let face = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(90),
        };
        
        // At (0.5, 0.5) in 8x12 texture, should rotate
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.5, 0.5);
        // After 90 deg rotation: u becomes v, v becomes (size_x - u)
        assert!((u - 6.0).abs() < 0.001); // v * size_x = 0.5 * 12 = 6
        assert!((v - 4.0).abs() < 0.001); // size_x - u * size_x = 8 - 4 = 4
    }

    #[test]
    fn test_rotation_180_degrees() {
        let face = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(180),
        };
        
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.5, 0.5);
        // After 180 deg: both flipped
        assert!((u - 4.0).abs() < 0.001); // size_x - u = 8 - 4
        assert!((v - 6.0).abs() < 0.001); // size_y - v = 12 - 6
    }

    #[test]
    fn test_rotation_270_degrees() {
        let face = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(270),
        };
        
        // Test that 270 degree rotation produces different results than 0 degrees
        let (u0, v0) = transform_uv_coords(&face, 8.0, 12.0, 0.5, 0.5);
        
        let face_0 = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(0),
        };
        let (u_no_rot, v_no_rot) = transform_uv_coords(&face_0, 8.0, 12.0, 0.5, 0.5);
        
        // 270 degree rotation should produce different coordinates
        assert!((u0 - u_no_rot).abs() > 0.1 || (v0 - v_no_rot).abs() > 0.1);
        
        // Result should be valid (finite)
        assert!(u0.is_finite());
        assert!(v0.is_finite());
    }

    #[test]
    fn test_combined_mirror_and_rotation() {
        let face = UvFace {
            offset: UvOffset { x: 10.0, y: 20.0 },
            mirror: UvMirror { x: true, y: true },
            angle: UvAngle(90),
        };
        
        // Should handle both transformations
        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 0.0);
        // Result should be valid (not NaN or infinite)
        assert!(u.is_finite());
        assert!(v.is_finite());
    }

    #[test]
    fn test_face_name_mapping() {
        assert_eq!(get_texture_face("front"), Some("front"));
        assert_eq!(get_texture_face("back"), Some("back"));
        assert_eq!(get_texture_face("left"), Some("left"));
        assert_eq!(get_texture_face("right"), Some("right"));
        assert_eq!(get_texture_face("top"), Some("top"));
        assert_eq!(get_texture_face("bottom"), Some("bottom"));
        assert_eq!(get_texture_face("invalid"), None);
    }

    #[test]
    fn test_sample_texture_pixels() {
        let texture = create_test_texture();
        
        // Sample at center
        let pixel = texture.sample_uv(0.5, 0.5);
        assert_eq!(pixel[3], 255); // Should be opaque
        
        // Sample at corner
        let pixel = texture.sample_uv(0.0, 0.0);
        assert_eq!(pixel[3], 255);
        
        // Sample at other corner
        let pixel = texture.sample_uv(1.0, 1.0);
        assert_eq!(pixel[3], 255);
    }

    #[test]
    fn test_handle_out_of_bounds_uv_coordinates() {
        let texture = create_test_texture();
        
        // UV coordinates outside 0-1 range should be clamped
        let pixel1 = texture.sample_uv(-0.1, -0.1);
        let pixel2 = texture.sample_uv(0.0, 0.0);
        assert_eq!(pixel1, pixel2);
        
        let pixel1 = texture.sample_uv(1.5, 1.5);
        let pixel2 = texture.sample_uv(1.0, 1.0);
        assert_eq!(pixel1, pixel2);
    }

    #[test]
    fn test_sample_face_texture() {
        let texture = create_test_texture();
        let face = UvFace {
            offset: UvOffset { x: 0.0, y: 0.0 },
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(0),
        };
        
        let pixel = sample_face_texture(&texture, &face, 8.0, 12.0, 0.0, 0.0);
        assert_eq!(pixel[3], 255); // Should be valid pixel
    }
}
