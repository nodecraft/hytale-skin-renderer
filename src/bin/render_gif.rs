//! Render animation to GIF
//!
//! This binary renders all frames of an animation and exports them as an animated GIF.

use hytale_skin_renderer::*;
use std::path::Path;

fn find_node_by_name<'a>(
    nodes: &'a [scene::SceneNode],
    name: &str,
) -> Option<&'a scene::SceneNode> {
    for node in nodes {
        if node.name == name {
            return Some(node);
        }
        if let Some(found) = find_node_by_name(&node.children, name) {
            return Some(found);
        }
    }
    None
}

fn collect_all_shapes_from_node(
    node: &scene::SceneNode,
    faces: &mut Vec<renderer::RenderableFace>,
    shapes: &mut Vec<models::Shape>,
) {
    if let Some(ref shape) = node.shape {
        if shape.visible {
            let geometry = geometry::generate_geometry(shape, node.transform);
            for face in geometry {
                faces.push(renderer::RenderableFace {
                    face,
                    transform: node.transform,
                    shape: Some(shape.clone()),
                    node_name: Some(node.name.clone()),
                    texture: None,
                    tint: None,
                });
            }
            shapes.push(shape.clone());
        }
    }

    // Recursively collect from children
    for child in &node.children {
        collect_all_shapes_from_node(child, faces, shapes);
    }
}

fn collect_body_parts(scene: &scene::SceneGraph) -> Vec<renderer::RenderableFace> {
    let mut faces = Vec::new();
    let mut shapes = Vec::new();

    // Helper to add a single node's shape (not recursive)
    let add_single_shape = |node: &scene::SceneNode,
                            faces: &mut Vec<renderer::RenderableFace>,
                            shapes: &mut Vec<models::Shape>| {
        if let Some(ref shape) = node.shape {
            if shape.visible {
                let geometry = geometry::generate_geometry(shape, node.transform);
                for face in geometry {
                    faces.push(renderer::RenderableFace {
                        face,
                        transform: node.transform,
                        shape: Some(shape.clone()),
                        node_name: Some(node.name.clone()),
                        texture: None,
                        tint: None,
                    });
                }
                shapes.push(shape.clone());
            }
        }
    };

    // Torso parts (single shapes, not recursive)
    for name in ["Pelvis", "Belly", "Chest"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            add_single_shape(node, &mut faces, &mut shapes);
        }
    }

    // Limbs (recursive - includes children like calves, feet, forearms, hands)
    for name in ["R-Thigh", "L-Thigh", "R-Arm", "L-Arm"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            collect_all_shapes_from_node(node, &mut faces, &mut shapes);
        }
    }

    // Head parts (single shapes)
    for name in ["Head", "Neck"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            add_single_shape(node, &mut faces, &mut shapes);
        }
    }

    // Eyelids (single shapes - quads)
    for name in ["L-Eyelid", "R-Eyelid", "L-Eyelid-Bot", "R-Eyelid-Bot"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            add_single_shape(node, &mut faces, &mut shapes);
        }
    }

    faces
}

fn main() {
    let model_path = Path::new("assets/Common/Characters/Player.blockymodel");
    let anim_path = Path::new("assets/Common/Characters/Animations/Default/Idle.blockyanim");

    log_info!("=== GIF Animation Renderer ===");
    log_info!("");

    // Parse blockymodel
    log_info!("Loading model: {:?}", model_path);
    let model = match models::parse_blockymodel_from_file(model_path) {
        Ok(m) => m,
        Err(e) => {
            log_error!("Error parsing blockymodel: {}", e);
            std::process::exit(1);
        }
    };

    // Load animation
    log_info!("Loading animation: {:?}", anim_path);
    let anim = match models::parse_blockyanim_from_file(anim_path) {
        Ok(a) => a,
        Err(e) => {
            log_error!("Error parsing animation: {}", e);
            std::process::exit(1);
        }
    };

    // Load texture
    let texture = if let Ok(tex) = texture::Texture::from_file(Path::new(
        "assets/Common/Characters/Player_Textures/Player_Greyscale.png",
    )) {
        log_info!("Loaded texture: Player_Greyscale.png");
        tex
    } else {
        log_info!("Could not load texture, using default white texture");
        let texture_image =
            image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 255, 255, 255]));
        texture::Texture::from_image(image::DynamicImage::ImageRgba8(texture_image))
    };

    // Camera setup
    let camera = camera::Camera::new(
        glam::Vec3::new(80.0, 50.0, 80.0),
        glam::Vec3::new(0.0, 50.0, 0.0),
        160.0,
    );

    // Animation parameters
    let total_frames = anim.duration;
    let frame_skip = 2; // Render every 2nd frame for smaller GIF
    let frame_delay_ms = 33u16; // ~30 FPS playback
    let output_size = 512u32;

    log_info!("");
    log_info!("Animation duration: {} frames", total_frames);
    log_info!("Rendering every {}th frame", frame_skip);
    log_info!(
        "Output: {}x{} @ ~{}fps",
        output_size,
        output_size,
        1000 / frame_delay_ms
    );
    log_info!("");

    // Render all frames
    let mut rendered_frames = Vec::new();
    let frames_to_render: Vec<u32> = (0..total_frames).step_by(frame_skip as usize).collect();

    for (i, frame) in frames_to_render.iter().enumerate() {
        log_print!(
            "\rRendering frame {}/{} (animation frame {})...",
            i + 1,
            frames_to_render.len(),
            frame
        );

        // Sample animation at this frame
        let pose = animation::sample_animation(&anim, *frame as f32);

        // Build scene with pose
        let scene = match scene::SceneGraph::from_blockymodel_with_pose(&model, &pose, None) {
            Ok(s) => s,
            Err(e) => {
                log_error!("\nError building scene graph at frame {}: {}", frame, e);
                std::process::exit(1);
            }
        };

        // Collect body part geometry
        let faces = collect_body_parts(&scene);

        // Render frame with debug colors
        let frame_image = match renderer::render_scene_with_shape_debug(
            &faces,
            &texture,
            &camera,
            output_size,
            output_size,
            true, // debug mode
        ) {
            Ok(img) => img,
            Err(e) => {
                log_error!("\nError rendering frame {}: {}", frame, e);
                std::process::exit(1);
            }
        };

        rendered_frames.push(frame_image);
    }

    log_info!(
        "\rRendered {} frames successfully!                    ",
        rendered_frames.len()
    );
    log_info!("");

    // Export as GIF
    let output_path = Path::new("idle_animation.gif");
    log_info!("Encoding GIF to {:?}...", output_path);

    match output::export_gif(&rendered_frames, output_path, frame_delay_ms) {
        Ok(()) => {
            log_info!("Successfully exported animation to {:?}", output_path);
        }
        Err(e) => {
            log_error!("Error exporting GIF: {}", e);
            std::process::exit(1);
        }
    }
}
