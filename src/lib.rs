//! Hytale Blockymodel Renderer
//!
//! A Rust library for parsing and rendering Hytale blockymodel files to PNG images.

pub mod animation;
pub mod camera;
pub mod error;
pub mod geometry;
pub mod math;
pub mod models;
pub mod output;
pub mod renderer;
pub mod scene;
pub mod skin;
pub mod texture;

pub use error::Error;
pub use error::Result;

/// High-level API for rendering a blockymodel to PNG
///
/// This function provides a convenient way to render a blockymodel file
/// to a PNG image, suitable for WASM integration.
pub fn render_blockymodel_to_png(
    model_path: &std::path::Path,
    texture_path: Option<&std::path::Path>,
    output_width: u32,
    output_height: u32,
) -> Result<image::RgbaImage> {
    // Parse blockymodel
    let model = models::parse_blockymodel_from_file(model_path)?;

    // Build scene graph
    let scene = scene::SceneGraph::from_blockymodel(&model)?;

    // Get visible shapes and generate geometry
    let visible_shapes = scene.get_visible_shapes();
    let mut faces = Vec::new();
    for (node, transform) in &visible_shapes {
        if let Some(ref shape) = node.shape {
            let geometry = geometry::generate_geometry(shape, *transform);
            for face in geometry {
                // Pass shape information along with face for texture layout
                faces.push((face, *transform, Some(shape.clone())));
            }
        }
    }

    // Load or create texture
    let texture = if let Some(tex_path) = texture_path {
        texture::Texture::from_file(tex_path)?
    } else {
        // Default white texture
        let texture_image =
            image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 255, 255, 255]));
        texture::Texture::from_image(image::DynamicImage::ImageRgba8(texture_image))
    };

    // Create camera and render
    let camera = camera::Camera::default_isometric();
    renderer::render_scene(&faces, &texture, &camera, output_width, output_height)
}
