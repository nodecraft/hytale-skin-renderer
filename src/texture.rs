//! Texture loading, UV coordinate mapping, and tint gradient support

use crate::error::Result;
use crate::models::{UvAngle, UvFace, UvOffset};
use image::{DynamicImage, GenericImageView, Rgba};
use std::path::Path;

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
        Ok(Texture {
            image,
            width,
            height,
        })
    }

    /// Load a texture from memory (PNG bytes)
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let image = image::load_from_memory(data)?;
        let (width, height) = image.dimensions();
        Ok(Texture {
            image,
            width,
            height,
        })
    }

    /// Get texture dimensions
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Sample a pixel at UV coordinates (0.0 to 1.0 range)
    ///
    /// Uses nearest-neighbor sampling with rounding for pixel-perfect rendering.
    /// This ensures clean, sharp lines without smoothing artifacts.
    pub fn sample_uv(&self, u: f32, v: f32) -> Rgba<u8> {
        // Round to nearest pixel for pixel-perfect sampling (no smoothing)
        let x = (u * self.width as f32 + 0.5).clamp(0.0, (self.width - 1) as f32) as u32;
        let y = (v * self.height as f32 + 0.5).clamp(0.0, (self.height - 1) as f32) as u32;
        self.image.get_pixel(x, y)
    }

    /// Sample a pixel using bilinear filtering for smoother, softer appearance
    ///
    /// Interpolates between 4 neighboring pixels to create a smoother result.
    /// Uses alpha-aware filtering to avoid transparency artifacts at boundaries.
    pub fn sample_uv_bilinear(&self, u: f32, v: f32) -> Rgba<u8> {
        let x = u * self.width as f32;
        let y = v * self.height as f32;

        // Get the four surrounding pixels
        let x0 = x.floor().clamp(0.0, (self.width - 1) as f32) as u32;
        let y0 = y.floor().clamp(0.0, (self.height - 1) as f32) as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);

        // Fractional parts for interpolation
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;

        // Get the four corner pixels
        let p00 = self.image.get_pixel(x0, y0);
        let p10 = self.image.get_pixel(x1, y0);
        let p01 = self.image.get_pixel(x0, y1);
        let p11 = self.image.get_pixel(x1, y1);

        // Check for alpha discontinuities - if mixing opaque and transparent, use nearest-neighbor
        let alpha_threshold = 128; // Consider pixels with alpha < 128 as transparent
        let alphas = [p00[3], p10[3], p01[3], p11[3]];
        let has_opaque = alphas.iter().any(|&a| a >= alpha_threshold);
        let has_transparent = alphas.iter().any(|&a| a < alpha_threshold);

        // If we have both opaque and transparent pixels, use nearest-neighbor to avoid gaps
        if has_opaque && has_transparent {
            // Use nearest-neighbor sampling - pick the closest pixel
            let nearest_x = if fx < 0.5 { x0 } else { x1 };
            let nearest_y = if fy < 0.5 { y0 } else { y1 };
            return self.image.get_pixel(nearest_x, nearest_y);
        }

        // All pixels have similar alpha - safe to use bilinear interpolation
        // Use simple RGB interpolation with alpha handling
        let lerp = |a: u8, b: u8, t: f32| -> u8 { ((a as f32 * (1.0 - t)) + (b as f32 * t)) as u8 };

        let lerp_rgba = |a: Rgba<u8>, b: Rgba<u8>, t: f32| -> Rgba<u8> {
            Rgba([
                lerp(a[0], b[0], t),
                lerp(a[1], b[1], t),
                lerp(a[2], b[2], t),
                lerp(a[3], b[3], t),
            ])
        };

        // Interpolate horizontally first
        let top = lerp_rgba(p00, p10, fx);
        let bottom = lerp_rgba(p01, p11, fx);

        // Then interpolate vertically
        lerp_rgba(top, bottom, fy)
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
        Texture {
            image,
            width,
            height,
        }
    }
}

/// A 1D tint gradient for colorizing greyscale textures
///
/// Hytale uses horizontal gradient images where:
/// - Left (x=0) = darkest shade (shadows)
/// - Right (x=width-1) = lightest shade (highlights)
///
/// The greyscale value from the texture is used as an X-coordinate
/// lookup into this gradient.
///
/// For fabric materials (like Colored_Cotton), the lookup is inverted:
/// dark greyscale values map to the bright end of the gradient.
#[derive(Debug, Clone)]
pub struct TintGradient {
    /// The colors in the gradient from dark (index 0) to light (index len-1)
    pixels: Vec<Rgba<u8>>,
    /// Whether to invert the lookup (for fabric materials)
    /// When true: dark greyscale → bright color, light greyscale → dark color
    inverted: bool,
    /// Brightness multiplier (1.0 = normal, >1.0 = brighter, <1.0 = darker)
    brightness: f32,
}

impl TintGradient {
    /// Load a tint gradient from a PNG file
    pub fn from_file(path: &Path) -> Result<Self> {
        let image = image::open(path)?;
        Ok(Self::from_image(&image))
    }

    /// Create a tint gradient from an image
    pub fn from_image(image: &DynamicImage) -> Self {
        let (width, height) = image.dimensions();
        let mut pixels = Vec::with_capacity(width as usize);

        // Sample along the horizontal center of the gradient
        let y = height / 2;
        for x in 0..width {
            pixels.push(image.get_pixel(x, y));
        }

        TintGradient {
            pixels,
            inverted: false,
            brightness: 1.0,
        }
    }

    /// Create a solid color "gradient" (no actual gradation)
    pub fn solid(color: Rgba<u8>) -> Self {
        TintGradient {
            pixels: vec![color; 256],
            inverted: false,
            brightness: 1.0,
        }
    }

    /// Create a white/identity gradient (outputs the greyscale value as RGB)
    pub fn identity() -> Self {
        let pixels: Vec<Rgba<u8>> = (0..=255)
            .map(|i| Rgba([i as u8, i as u8, i as u8, 255]))
            .collect();
        TintGradient {
            pixels,
            inverted: false,
            brightness: 1.0,
        }
    }

    /// Set inverted lookup mode (for fabric materials)
    ///
    /// When inverted, dark greyscale values map to bright colors
    /// and light greyscale values map to dark colors.
    pub fn with_inverted(mut self, inverted: bool) -> Self {
        self.inverted = inverted;
        self
    }

    /// Set brightness multiplier (1.0 = normal, >1.0 = brighter, <1.0 = darker)
    ///
    /// This adjusts the greyscale value before lookup, allowing fine-tuning
    /// of brightness without full inversion.
    pub fn with_brightness(mut self, brightness: f32) -> Self {
        self.brightness = brightness;
        self
    }

    /// Lookup a color by greyscale value (0.0 = darkest, 1.0 = brightest)
    ///
    /// Uses precise floating point calculation for accurate gradient mapping.
    pub fn lookup(&self, grey: f32) -> Rgba<u8> {
        if self.pixels.is_empty() {
            return Rgba([255, 255, 255, 255]);
        }

        // Use precise calculation: map grey (0.0-1.0) to gradient index
        // Round to nearest for better precision than truncation
        let len = self.pixels.len() as f32;
        let index = (grey * (len - 1.0) + 0.5).clamp(0.0, len - 1.0) as usize;
        self.pixels[index.min(self.pixels.len() - 1)]
    }

    /// Lookup by integer greyscale value (0-255)
    ///
    /// If the gradient is inverted, dark values map to bright colors.
    /// Brightness multiplier is applied to adjust the effective greyscale value.
    /// Uses precise integer math for cleaner, more defined lines.
    pub fn lookup_u8(&self, grey: u8) -> Rgba<u8> {
        let mut effective_grey = if self.inverted { 255 - grey } else { grey };

        // Apply brightness adjustment with precise clamping
        if self.brightness != 1.0 {
            effective_grey = ((effective_grey as f32 * self.brightness)
                .round()
                .clamp(0.0, 255.0)) as u8;
        }

        // Convert to normalized float for lookup (preserves precision)
        self.lookup(effective_grey as f32 / 255.0)
    }

    /// Get the number of colors in the gradient
    pub fn len(&self) -> usize {
        self.pixels.len()
    }

    /// Check if the gradient is empty
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }
}

/// Apply a tint gradient to a greyscale pixel
///
/// Takes the luminance of the input pixel and uses it to lookup
/// a color from the gradient.
pub fn apply_tint(pixel: Rgba<u8>, gradient: &TintGradient) -> Rgba<u8> {
    // Use the red channel as luminance (greyscale textures have R=G=B)
    let luminance = pixel[0];
    let mut tinted = gradient.lookup_u8(luminance);
    // Preserve original alpha
    tinted[3] = pixel[3];
    tinted
}

/// Transform UV coordinates based on face settings
pub fn transform_uv_coords(face: &UvFace, size_x: f32, size_y: f32, u: f32, v: f32) -> (f32, f32) {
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
    let (rotated_u, rotated_v) =
        apply_rotation(tex_u, tex_v, face.offset, size_x, size_y, face.angle);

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
            // Rotate 90 degrees: Region extends Left (-X) and Down (+Y)
            // offset is Top-Right of the texture region
            let new_u = offset.x - rel_v;
            let new_v = offset.y + rel_u;
            (new_u, new_v)
        }
        180 => {
            // Rotate 180 degrees: Region extends Left (-X) and Up (-Y)
            // offset is Bottom-Right of the texture region
            let new_u = offset.x - rel_u;
            let new_v = offset.y - rel_v;
            (new_u, new_v)
        }
        270 => {
            // Rotate 270 degrees: Region extends Right (+X) and Up (-Y)
            // offset is Bottom-Left of the texture region
            let new_u = offset.x + rel_v;
            let new_v = offset.y - rel_u;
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

/// Sample texture for a face using bilinear filtering for smoother appearance
pub fn sample_face_texture_bilinear(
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

    texture.sample_uv_bilinear(uv_u, uv_v)
}

/// Sample texture for a face with tint gradient applied
///
/// This samples the greyscale texture and uses the luminance value
/// to look up the final color from the tint gradient.
pub fn sample_face_texture_tinted(
    texture: &Texture,
    face: &UvFace,
    size_x: f32,
    size_y: f32,
    u: f32,
    v: f32,
    tint: &TintGradient,
) -> Rgba<u8> {
    let pixel = sample_face_texture(texture, face, size_x, size_y, u, v);
    apply_tint(pixel, tint)
}

/// Sample texture for a face with tint gradient applied using bilinear filtering
pub fn sample_face_texture_tinted_bilinear(
    texture: &Texture,
    face: &UvFace,
    size_x: f32,
    size_y: f32,
    u: f32,
    v: f32,
    tint: &TintGradient,
) -> Rgba<u8> {
    let pixel = sample_face_texture_bilinear(texture, face, size_x, size_y, u, v);
    apply_tint(pixel, tint)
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
    use crate::models::{UvAngle, UvFace, UvMirror, UvOffset};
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
            offset: UvOffset { x: 10.0, y: 10.0 }, // Offset acts as Top-Right
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(90),
        };

        // Size 8x12
        // Face TL (0,0) -> Tex (ox, oy) = (10, 10)
        // Face TR (8,0) -> Tex (ox, oy+8) = (10, 18)
        // Face BL (0,12) -> Tex (ox-12, oy) = (-2, 10)
        // Face BR (8,12) -> Tex (ox-12, oy+8) = (-2, 18)

        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 0.0);
        assert!((u - 10.0).abs() < 0.001);
        assert!((v - 10.0).abs() < 0.001);

        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 1.0, 0.0); // rel_u=8, rel_v=0
                                                                      // new_u = 10 - 0 = 10
                                                                      // new_v = 10 + 8 = 18
        assert!((u - 10.0).abs() < 0.001);
        assert!((v - 18.0).abs() < 0.001);
    }

    #[test]
    fn test_rotation_180_degrees() {
        let face = UvFace {
            offset: UvOffset { x: 10.0, y: 10.0 }, // Offset acts as Bottom-Right
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(180),
        };

        // Size 8x12
        // Face TL (0,0) -> Tex (10, 10)
        // Face BR (8,12) -> Tex (10-8, 10-12) = (2, -2)

        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 0.0);
        assert!((u - 10.0).abs() < 0.001);
        assert!((v - 10.0).abs() < 0.001);

        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 1.0, 1.0); // rel_u=8, rel_v=12
        assert!((u - 2.0).abs() < 0.001);
        assert!((v - (-2.0)).abs() < 0.001);
    }

    #[test]
    fn test_rotation_270_degrees() {
        let face = UvFace {
            offset: UvOffset { x: 10.0, y: 10.0 }, // Offset acts as Bottom-Left
            mirror: UvMirror { x: false, y: false },
            angle: UvAngle(270),
        };

        // Size 8x12
        // Face TL (0,0) -> Tex (10, 10)
        // Face TR (8,0) -> Tex (10, 10-8) = (10, 2)
        // Face BL (0,12) -> Tex (10+12, 10) = (22, 10)
        // Face BR (8,12) -> Tex (10+12, 10-8) = (22, 2)

        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 0.0, 0.0);
        assert!((u - 10.0).abs() < 0.001);
        assert!((v - 10.0).abs() < 0.001);

        let (u, v) = transform_uv_coords(&face, 8.0, 12.0, 1.0, 1.0); // rel_u=8, rel_v=12
                                                                      // new_u = 10 + 12 = 22
                                                                      // new_v = 10 - 8 = 2
        assert!((u - 22.0).abs() < 0.001);
        assert!((v - 2.0).abs() < 0.001);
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

    // TintGradient tests

    fn create_test_gradient() -> TintGradient {
        // Create a gradient from black to white
        let mut img = RgbaImage::new(256, 1);
        for x in 0..256 {
            img.put_pixel(x, 0, Rgba([x as u8, x as u8, x as u8, 255]));
        }
        TintGradient::from_image(&image::DynamicImage::ImageRgba8(img))
    }

    fn create_colored_gradient() -> TintGradient {
        // Create a gradient from dark brown to light peach (like skin tone)
        let mut img = RgbaImage::new(256, 1);
        for x in 0..256 {
            let t = x as f32 / 255.0;
            let r = (80.0 + t * 175.0) as u8; // 80 -> 255
            let g = (40.0 + t * 180.0) as u8; // 40 -> 220
            let b = (30.0 + t * 170.0) as u8; // 30 -> 200
            img.put_pixel(x, 0, Rgba([r, g, b, 255]));
        }
        TintGradient::from_image(&image::DynamicImage::ImageRgba8(img))
    }

    #[test]
    fn test_tint_gradient_identity() {
        let gradient = TintGradient::identity();
        assert_eq!(gradient.len(), 256);

        // Black should return black
        let black = gradient.lookup(0.0);
        assert_eq!(black[0], 0);
        assert_eq!(black[1], 0);
        assert_eq!(black[2], 0);

        // White should return white
        let white = gradient.lookup(1.0);
        assert_eq!(white[0], 255);
        assert_eq!(white[1], 255);
        assert_eq!(white[2], 255);

        // Mid-grey should return mid-grey
        let mid = gradient.lookup(0.5);
        assert!((mid[0] as i32 - 127).abs() <= 1);
    }

    #[test]
    fn test_tint_gradient_solid() {
        let red = Rgba([255, 0, 0, 255]);
        let gradient = TintGradient::solid(red);

        // All lookups should return the same color
        assert_eq!(gradient.lookup(0.0), red);
        assert_eq!(gradient.lookup(0.5), red);
        assert_eq!(gradient.lookup(1.0), red);
    }

    #[test]
    fn test_tint_gradient_lookup() {
        let gradient = create_test_gradient();

        // Dark end
        let dark = gradient.lookup(0.0);
        assert!(dark[0] < 10);

        // Light end
        let light = gradient.lookup(1.0);
        assert!(light[0] > 245);

        // Middle
        let mid = gradient.lookup(0.5);
        assert!(mid[0] > 100 && mid[0] < 160);
    }

    #[test]
    fn test_tint_gradient_lookup_u8() {
        let gradient = create_test_gradient();

        let dark = gradient.lookup_u8(0);
        let light = gradient.lookup_u8(255);

        assert!(dark[0] < 10);
        assert!(light[0] > 245);
    }

    #[test]
    fn test_apply_tint() {
        let gradient = create_colored_gradient();

        // Dark pixel should map to dark end of gradient
        let dark_pixel = Rgba([50, 50, 50, 255]);
        let tinted_dark = apply_tint(dark_pixel, &gradient);
        // Should be brownish (more red than green/blue)
        assert!(tinted_dark[0] > tinted_dark[2]);

        // Light pixel should map to light end of gradient
        let light_pixel = Rgba([200, 200, 200, 255]);
        let tinted_light = apply_tint(light_pixel, &gradient);
        // Should be lighter/peachy
        assert!(tinted_light[0] > 150);
        assert!(tinted_light[1] > 100);
    }

    #[test]
    fn test_apply_tint_preserves_alpha() {
        let gradient = TintGradient::identity();

        // Transparent pixel
        let transparent = Rgba([128, 128, 128, 64]);
        let tinted = apply_tint(transparent, &gradient);
        assert_eq!(tinted[3], 64); // Alpha preserved

        // Opaque pixel
        let opaque = Rgba([128, 128, 128, 255]);
        let tinted = apply_tint(opaque, &gradient);
        assert_eq!(tinted[3], 255); // Alpha preserved
    }

    #[test]
    fn test_tint_gradient_clamps_out_of_range() {
        let gradient = create_test_gradient();

        // Values outside 0-1 should be clamped
        let below = gradient.lookup(-0.5);
        let at_zero = gradient.lookup(0.0);
        assert_eq!(below, at_zero);

        let above = gradient.lookup(1.5);
        let at_one = gradient.lookup(1.0);
        assert_eq!(above, at_one);
    }

    #[test]
    fn test_tint_gradient_inverted() {
        let gradient = create_test_gradient();
        let inverted_gradient = create_test_gradient().with_inverted(true);

        // Normal: dark grey (0) → dark color (left of gradient)
        // Inverted: dark grey (0) → bright color (right of gradient)
        let dark_normal = gradient.lookup_u8(0);
        let dark_inverted = inverted_gradient.lookup_u8(0);

        // Normal: bright grey (255) → bright color (right of gradient)
        // Inverted: bright grey (255) → dark color (left of gradient)
        let bright_normal = gradient.lookup_u8(255);
        let bright_inverted = inverted_gradient.lookup_u8(255);

        // Inverted dark should equal normal bright
        assert_eq!(dark_inverted, bright_normal);
        // Inverted bright should equal normal dark
        assert_eq!(bright_inverted, dark_normal);
    }
}
