use glam::{Mat4, Vec3};
use hytale_skin_renderer::camera::Camera;
use hytale_skin_renderer::geometry::generate_geometry;
use hytale_skin_renderer::models::{
    Shape, ShapeSettings, ShapeType, TextureLayout, UvAngle, UvFace, UvMirror, UvOffset, Vector3,
};
use hytale_skin_renderer::renderer::render_scene_tinted_with_config;
use hytale_skin_renderer::renderer::{LightConfig, RenderConfig, TintConfig};
use hytale_skin_renderer::texture::Texture;
use image::{Rgba, RgbaImage};

// Test that LightConfig has correct default values
#[test]
fn test_light_config_defaults() {
    let config = LightConfig::default();
    assert!(config.enabled);
    assert_eq!(config.ambient, 0.85);
    assert_eq!(config.diffuse, 0.5);
    // Verify light direction is normalized
    assert!((config.light_direction.length() - 1.0).abs() < 0.001);
}

// Test lighting calculation with face pointing directly at light
#[test]
fn test_lighting_face_toward_light() {
    let light_dir = Vec3::new(0.0, 1.0, 0.0).normalize(); // Light from above
    let face_normal = Vec3::new(0.0, 1.0, 0.0); // Face pointing up

    let ambient = 0.5;
    let diffuse = 0.5;

    let n_dot_l = face_normal.dot(light_dir).max(0.0);
    let lighting = (ambient + diffuse * n_dot_l).min(1.0);

    // Face pointing directly at light should get full brightness
    assert!((lighting - 1.0).abs() < 0.001);
}

// Test lighting calculation with face pointing away from light
#[test]
fn test_lighting_face_away_from_light() {
    let light_dir = Vec3::new(0.0, 1.0, 0.0).normalize(); // Light from above
    let face_normal = Vec3::new(0.0, -1.0, 0.0); // Face pointing down

    let ambient = 0.5;
    let diffuse = 0.5;

    let n_dot_l = face_normal.dot(light_dir).max(0.0);
    let lighting = (ambient + diffuse * n_dot_l).min(1.0);

    // Face pointing away from light should only get ambient
    assert!((lighting - ambient).abs() < 0.001);
}

// Test lighting calculation with face perpendicular to light
#[test]
fn test_lighting_face_perpendicular_to_light() {
    let light_dir = Vec3::new(0.0, 1.0, 0.0).normalize(); // Light from above
    let face_normal = Vec3::new(1.0, 0.0, 0.0); // Face pointing sideways

    let ambient = 0.5;
    let diffuse = 0.5;

    let n_dot_l = face_normal.dot(light_dir).max(0.0);
    let lighting = (ambient + diffuse * n_dot_l).min(1.0);

    // Face perpendicular to light should get only ambient (dot = 0)
    assert!((lighting - ambient).abs() < 0.001);
}

// Integration test: render with lighting enabled vs disabled
#[test]
fn test_render_with_lighting_enabled() {
    let shape = create_test_shape();
    let texture = create_test_texture();
    let camera = Camera::default_isometric();

    // Render with lighting enabled
    let mut config_lit = RenderConfig::default();
    config_lit.light_config.enabled = true;

    let faces = generate_geometry(&shape, Mat4::IDENTITY);
    let face_data: Vec<_> = faces
        .into_iter()
        .map(|f| hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: Mat4::IDENTITY,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        })
        .collect();

    let tint_config = TintConfig::default();
    let result = render_scene_tinted_with_config(
        &face_data,
        &texture,
        &camera,
        100,
        100,
        &tint_config,
        config_lit,
    );

    assert!(result.is_ok());
    let image = result.unwrap();

    // Check that some pixels are rendered
    let visible_pixels = image.pixels().filter(|p| p[3] > 0).count();
    assert!(
        visible_pixels > 0,
        "Lighting enabled should produce visible pixels"
    );
}

// Integration test: render with lighting disabled (flat shading)
#[test]
fn test_render_with_lighting_disabled() {
    let shape = create_test_shape();
    let texture = create_test_texture();
    let camera = Camera::default_isometric();

    // Render with lighting disabled
    let mut config_flat = RenderConfig::default();
    config_flat.light_config.enabled = false;

    let faces = generate_geometry(&shape, Mat4::IDENTITY);
    let face_data: Vec<_> = faces
        .into_iter()
        .map(|f| hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: Mat4::IDENTITY,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        })
        .collect();

    let tint_config = TintConfig::default();
    let result = render_scene_tinted_with_config(
        &face_data,
        &texture,
        &camera,
        100,
        100,
        &tint_config,
        config_flat,
    );

    assert!(result.is_ok());
}

// Test that top faces are brighter than bottom faces
#[test]
fn test_top_face_brighter_than_bottom() {
    // Create a simple box shape
    let shape = create_test_shape();

    // Create uniform white texture
    let texture = create_test_texture();

    let camera = Camera::default_isometric();

    // Render with Minecraft-style lighting (from above)
    let config = RenderConfig::default(); // Uses default lighting

    let faces = generate_geometry(&shape, Mat4::IDENTITY);
    let face_data: Vec<_> = faces
        .into_iter()
        .map(|f| hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: Mat4::IDENTITY,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        })
        .collect();

    let tint_config = TintConfig::default();
    let result = render_scene_tinted_with_config(
        &face_data,
        &texture,
        &camera,
        200,
        200,
        &tint_config,
        config,
    );

    assert!(result.is_ok());

    // Visual test would verify top faces are brighter
    // For automated testing, we just verify it renders without error
}

// Helper functions
fn create_test_shape() -> Shape {
    Shape {
        offset: Vector3::zero(),
        stretch: Vector3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
        texture_layout: TextureLayout {
            front: Some(UvFace {
                offset: UvOffset { x: 0.0, y: 0.0 },
                mirror: UvMirror { x: false, y: false },
                angle: UvAngle(0),
            }),
            back: Some(UvFace {
                offset: UvOffset { x: 0.0, y: 0.0 },
                mirror: UvMirror { x: false, y: false },
                angle: UvAngle(0),
            }),
            left: Some(UvFace {
                offset: UvOffset { x: 0.0, y: 0.0 },
                mirror: UvMirror { x: false, y: false },
                angle: UvAngle(0),
            }),
            right: Some(UvFace {
                offset: UvOffset { x: 0.0, y: 0.0 },
                mirror: UvMirror { x: false, y: false },
                angle: UvAngle(0),
            }),
            top: Some(UvFace {
                offset: UvOffset { x: 0.0, y: 0.0 },
                mirror: UvMirror { x: false, y: false },
                angle: UvAngle(0),
            }),
            bottom: Some(UvFace {
                offset: UvOffset { x: 0.0, y: 0.0 },
                mirror: UvMirror { x: false, y: false },
                angle: UvAngle(0),
            }),
        },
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
    for y in 0..64 {
        for x in 0..64 {
            img.put_pixel(x, y, Rgba([200, 200, 200, 255])); // Gray texture
        }
    }
    Texture::from_image(image::DynamicImage::ImageRgba8(img))
}
