//! Integration tests for full rendering pipeline

use hytale_skin_renderer::*;
use std::path::Path;

#[test]
fn test_render_empty_cube() {
    let model_path = Path::new("tests/fixtures/Empty_Cube.blockymodel");
    if !model_path.exists() {
        eprintln!("Skipping test: Empty_Cube.blockymodel not found");
        return;
    }

    // Parse blockymodel
    let model = models::parse_blockymodel_from_file(model_path).unwrap();
    assert!(!model.nodes.is_empty());

    // Build scene graph
    let scene = scene::SceneGraph::from_blockymodel(&model).unwrap();

    // Get visible shapes
    let visible_shapes = scene.get_visible_shapes();
    assert!(!visible_shapes.is_empty());

    // Generate geometry
    let mut faces = Vec::new();
    for (node, transform) in &visible_shapes {
        if let Some(ref shape) = node.shape {
            let geometry = geometry::generate_geometry(shape, *transform);
            for face in geometry {
                // Pass shape information along with face for texture layout
                faces.push(renderer::RenderableFace {
                    face,
                    transform: *transform,
                    shape: Some(shape.clone()),
                    node_name: None,
                    texture: None,
                    tint: None,
                });
            }
        }
    }

    // Create a simple test texture
    let texture_image = image::RgbaImage::new(64, 64);
    let texture = texture::Texture::from_image(image::DynamicImage::ImageRgba8(texture_image));

    // Create camera
    let camera = camera::Camera::default_isometric();

    // Render
    let result = renderer::render_scene(&faces, &texture, &camera, 256, 256);
    assert!(result.is_ok());

    let image = result.unwrap();
    assert_eq!(image.width(), 256);
    assert_eq!(image.height(), 256);

    // Verify PNG is valid
    let png_bytes = output::export_png_bytes(&image).unwrap();
    assert!(!png_bytes.is_empty());
    assert_eq!(
        &png_bytes[0..8],
        &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
    );
}

#[test]
fn test_render_player_model() {
    let model_path = Path::new("tests/fixtures/Player.blockymodel");
    if !model_path.exists() {
        eprintln!("Skipping test: Player.blockymodel not found");
        return;
    }

    // Parse blockymodel
    let model = models::parse_blockymodel_from_file(model_path).unwrap();
    assert!(!model.nodes.is_empty());

    // Build scene graph
    let scene = scene::SceneGraph::from_blockymodel(&model).unwrap();

    // Get visible shapes
    let visible_shapes = scene.get_visible_shapes();
    assert!(!visible_shapes.is_empty());

    // Generate geometry
    let mut faces = Vec::new();
    for (node, transform) in &visible_shapes {
        if let Some(ref shape) = node.shape {
            let geometry = geometry::generate_geometry(shape, *transform);
            for face in geometry {
                // Pass shape information along with face for texture layout
                faces.push(renderer::RenderableFace {
                    face,
                    transform: *transform,
                    shape: Some(shape.clone()),
                    node_name: None,
                    texture: None,
                    tint: None,
                });
            }
        }
    }

    // Create a simple test texture
    let texture_image = image::RgbaImage::new(256, 256);
    let texture = texture::Texture::from_image(image::DynamicImage::ImageRgba8(texture_image));

    // Create camera
    let camera = camera::Camera::default_isometric();

    // Render
    let result = renderer::render_scene(&faces, &texture, &camera, 512, 512);
    assert!(result.is_ok());

    let image = result.unwrap();
    assert_eq!(image.width(), 512);
    assert_eq!(image.height(), 512);

    // Verify PNG is valid
    let png_bytes = output::export_png_bytes(&image).unwrap();
    assert!(!png_bytes.is_empty());
}
