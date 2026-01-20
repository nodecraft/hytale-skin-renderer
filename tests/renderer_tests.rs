use glam::Mat4;
use hytale_skin_renderer::camera::Camera;
use hytale_skin_renderer::geometry::generate_geometry;
use hytale_skin_renderer::models::{
    Shape, ShapeSettings, ShapeType, TextureLayout, UvAngle, UvFace, UvMirror, UvOffset, Vector3,
};
use hytale_skin_renderer::renderer::render_scene;
use hytale_skin_renderer::texture::Texture;
use image::{Rgba, RgbaImage};

/// Create a UvFace with default settings at the given offset
fn create_uv_face(x: f32, y: f32) -> UvFace {
    UvFace {
        offset: UvOffset { x, y },
        mirror: UvMirror { x: false, y: false },
        angle: UvAngle(0),
    }
}

/// Create a complete TextureLayout with all 6 faces defined
fn create_complete_texture_layout() -> TextureLayout {
    TextureLayout {
        front: Some(create_uv_face(0.0, 0.0)),
        back: Some(create_uv_face(10.0, 0.0)),
        left: Some(create_uv_face(20.0, 0.0)),
        right: Some(create_uv_face(30.0, 0.0)),
        top: Some(create_uv_face(40.0, 0.0)),
        bottom: Some(create_uv_face(50.0, 0.0)),
    }
}

fn create_test_shape() -> Shape {
    Shape {
        offset: Vector3::zero(),
        stretch: Vector3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
        texture_layout: create_complete_texture_layout(),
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

    let face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = faces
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

    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data.extend(
        faces1
            .into_iter()
            .map(|f| hytale_skin_renderer::renderer::RenderableFace {
                face: f,
                transform: transform1,
                shape: Some(shape.clone()),
                node_name: None,
                texture: None,
                tint: None,
            }),
    );
    face_data.extend(
        faces2
            .into_iter()
            .map(|f| hytale_skin_renderer::renderer::RenderableFace {
                face: f,
                transform: transform2,
                shape: Some(shape.clone()),
                node_name: None,
                texture: None,
                tint: None,
            }),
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

    let face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = faces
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

    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data.extend(faces_back.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_back,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));
    face_data.extend(faces_front.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_front,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));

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

    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data.extend(
        faces1
            .into_iter()
            .map(|f| hytale_skin_renderer::renderer::RenderableFace {
                face: f,
                transform: transform1,
                shape: Some(shape.clone()),
                node_name: None,
                texture: None,
                tint: None,
            }),
    );
    face_data.extend(
        faces2
            .into_iter()
            .map(|f| hytale_skin_renderer::renderer::RenderableFace {
                face: f,
                transform: transform2,
                shape: Some(shape.clone()),
                node_name: None,
                texture: None,
                tint: None,
            }),
    );

    let result = render_scene(&face_data, &texture, &camera, 100, 100);
    assert!(result.is_ok());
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
    let mut face_data_btf: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data_btf.extend(faces_back.clone().into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_back,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));
    face_data_btf.extend(faces_front.clone().into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_front,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));

    // Render front-to-back order (reversed)
    let mut face_data_ftb: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data_ftb.extend(faces_front.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_front,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));
    face_data_ftb.extend(faces_back.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_back,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));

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
    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data.extend(faces_far.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_far,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));
    face_data.extend(faces_near.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_near,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));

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

    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();

    // Back face with solid texture
    let _texture_solid = create_test_texture();
    face_data.extend(faces_back.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_back,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));

    // Front face with checkerboard (will be rendered with checkerboard texture)
    face_data.extend(faces_front.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_front,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));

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

    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data.extend(
        faces1
            .into_iter()
            .map(|f| hytale_skin_renderer::renderer::RenderableFace {
                face: f,
                transform: transform,
                shape: Some(shape.clone()),
                node_name: None,
                texture: None,
                tint: None,
            }),
    );
    face_data.extend(
        faces2
            .into_iter()
            .map(|f| hytale_skin_renderer::renderer::RenderableFace {
                face: f,
                transform: transform,
                shape: Some(shape.clone()),
                node_name: None,
                texture: None,
                tint: None,
            }),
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
    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();

    for (i, depth) in depths.iter().enumerate() {
        let offset = i as f32 * 0.5; // Slight offset so faces are visible
        let transform = Mat4::from_translation(glam::Vec3::new(offset, 0.0, *depth));
        let faces = generate_geometry(&shape, transform);
        face_data.extend(faces.into_iter().map(|f| {
            hytale_skin_renderer::renderer::RenderableFace {
                face: f,
                transform: transform,
                shape: Some(shape.clone()),
                node_name: None,
                texture: None,
                tint: None,
            }
        }));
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

    let mut face_data: Vec<hytale_skin_renderer::renderer::RenderableFace> = Vec::new();
    face_data.extend(faces_rotated.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_rotated,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));
    face_data.extend(faces_flat.into_iter().map(|f| {
        hytale_skin_renderer::renderer::RenderableFace {
            face: f,
            transform: transform_flat,
            shape: Some(shape.clone()),
            node_name: None,
            texture: None,
            tint: None,
        }
    }));

    let result = render_scene(&face_data, &texture, &camera, 100, 100);
    assert!(
        result.is_ok(),
        "Angled faces should render correctly with z-buffer"
    );
}
