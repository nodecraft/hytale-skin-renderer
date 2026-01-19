use glam::Mat4;
use hytale_skin_renderer::geometry::generate_geometry;
use hytale_skin_renderer::models::{
    QuadNormal, Shape, ShapeSettings, ShapeType, TextureLayout, Vector3,
};

#[test]
fn test_double_sided_quad_uvs() {
    let shape = Shape {
        offset: Vector3::zero(),
        stretch: Vector3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
        texture_layout: TextureLayout::default(),
        shape_type: ShapeType::Quad,
        settings: ShapeSettings {
            size: Some(Vector3 {
                x: 10.0,
                y: 10.0,
                z: 0.0,
            }),
            normal: Some(QuadNormal::PosZ),
            is_piece: None,
            is_static_box: None,
        },
        unwrap_mode: "custom".to_string(),
        visible: true,
        double_sided: true,
        shading_mode: "flat".to_string(),
    };

    let transform = Mat4::IDENTITY;
    let faces = generate_geometry(&shape, transform);

    // Should have 2 faces (front and back)
    assert_eq!(faces.len(), 2);

    let front_face = &faces[0];
    let back_face = &faces[1];

    // Front face should have front texture face
    assert_eq!(front_face.texture_face, "front");
    // Back face should also use front texture face mapping but with reversed vertices
    assert_eq!(back_face.texture_face, "front");

    // UVs should be identical (not mirrored or default)
    for i in 0..4 {
        // Front face vertices are 0, 1, 2, 3
        // Back face vertices are reversed: 3, 2, 1, 0
        let front_uv = front_face.vertices[i].uv;
        let back_uv = back_face.vertices[3 - i].uv;
        assert_eq!(front_uv, back_uv, "UV mismatch at vertex {}", i);
    }
}
