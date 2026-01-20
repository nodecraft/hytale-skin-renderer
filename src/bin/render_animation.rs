//! CLI tool for rendering animations to GIF
//!
//! Usage:
//!   render-animation --model <MODEL> --animation <ANIM> [OPTIONS]
//!
//! Examples:
//!   render-animation -m Player.blockymodel -a Idle.blockyanim -c 2 -o idle.gif
//!   render-animation --model Player.blockymodel --animation Walk.blockyanim --cycles 3 --fps 30

use clap::Parser;
use hytale_skin_renderer::*;
use std::path::Path;

/// CLI tool for rendering Hytale animations to GIF
#[derive(Parser, Debug)]
#[command(name = "render-animation")]
#[command(about = "Render Hytale animations to animated GIF", long_about = None)]
struct Args {
    /// Path to the blockymodel file
    #[arg(
        short,
        long,
        default_value = "assets/Common/Characters/Player.blockymodel"
    )]
    model: String,

    /// Path to the blockyanim animation file
    #[arg(
        short,
        long,
        default_value = "assets/Common/Characters/Animations/Default/Idle.blockyanim"
    )]
    animation: String,

    /// Number of animation cycles to render
    #[arg(short, long, default_value_t = 1)]
    cycles: u32,

    /// Output GIF file path
    #[arg(short, long, default_value = "animation.gif")]
    output: String,

    /// Target FPS for the output GIF (will skip frames to achieve this)
    #[arg(long, default_value_t = 30)]
    fps: u32,

    /// Output image size (width and height)
    #[arg(short, long, default_value_t = 512)]
    size: u32,

    /// Use debug colors instead of textures
    #[arg(long)]
    debug_colors: bool,

    /// Path to texture file (optional, uses default if not specified)
    #[arg(short, long)]
    texture: Option<String>,
}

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
    texture_size: Option<(u32, u32)>,
) {
    if let Some(ref shape) = node.shape {
        if shape.visible {
            let geom = geometry::generate_geometry(shape, node.transform);
            for face in geom {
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

    for child in &node.children {
        collect_all_shapes_from_node(child, faces, shapes, texture_size);
    }
}

fn collect_body_parts(
    scene: &scene::SceneGraph,
    texture_size: Option<(u32, u32)>,
) -> Vec<renderer::RenderableFace> {
    let mut faces = Vec::new();
    let mut shapes = Vec::new();

    let add_single_shape = |node: &scene::SceneNode,
                            faces: &mut Vec<renderer::RenderableFace>,
                            shapes: &mut Vec<models::Shape>| {
        if let Some(ref shape) = node.shape {
            if shape.visible {
                let geom = geometry::generate_geometry(shape, node.transform);
                for face in geom {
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

    // Torso parts
    for name in ["Pelvis", "Belly", "Chest"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            add_single_shape(node, &mut faces, &mut shapes);
        }
    }

    // Limbs (recursive)
    for name in ["R-Thigh", "L-Thigh", "R-Arm", "L-Arm"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            collect_all_shapes_from_node(node, &mut faces, &mut shapes, texture_size);
        }
    }

    // Head parts
    for name in ["Head", "Neck"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            add_single_shape(node, &mut faces, &mut shapes);
        }
    }

    // Eyelids
    for name in ["L-Eyelid", "R-Eyelid", "L-Eyelid-Bot", "R-Eyelid-Bot"] {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            add_single_shape(node, &mut faces, &mut shapes);
        }
    }

    faces
}

fn main() {
    let args = Args::parse();

    log_info!("=== Hytale Animation Renderer ===");
    log_info!("");

    // Load model
    log_info!("Loading model: {}", args.model);
    let model = match models::parse_blockymodel_from_file(Path::new(&args.model)) {
        Ok(m) => m,
        Err(e) => {
            log_error!("Error loading model: {}", e);
            std::process::exit(1);
        }
    };

    // Load animation
    log_info!("Loading animation: {}", args.animation);
    let anim = match models::parse_blockyanim_from_file(Path::new(&args.animation)) {
        Ok(a) => a,
        Err(e) => {
            log_error!("Error loading animation: {}", e);
            std::process::exit(1);
        }
    };

    // Load texture
    let texture = if let Some(tex_path) = &args.texture {
        match texture::Texture::from_file(Path::new(tex_path)) {
            Ok(tex) => {
                log_info!("Loaded texture: {}", tex_path);
                tex
            }
            Err(e) => {
                log_error!("Error loading texture: {}", e);
                std::process::exit(1);
            }
        }
    } else {
        // Try default texture
        if let Ok(tex) = texture::Texture::from_file(Path::new(
            "assets/Common/Characters/Player_Textures/Player_Greyscale.png",
        )) {
            log_info!("Loaded default texture");
            tex
        } else {
            log_info!("Using white fallback texture");
            let img = image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 255, 255, 255]));
            texture::Texture::from_image(image::DynamicImage::ImageRgba8(img))
        }
    };

    // Camera setup
    let camera = camera::Camera::new(
        glam::Vec3::new(80.0, 50.0, 80.0),
        glam::Vec3::new(0.0, 50.0, 0.0),
        160.0,
    );

    // Calculate frames to render
    let anim_duration = anim.duration;
    let total_anim_frames = anim_duration * args.cycles;

    // Calculate frame skip to achieve target FPS
    // Hytale animations are 60 FPS, so skip frames to get target FPS
    let source_fps = 60u32;
    let frame_skip = (source_fps / args.fps).max(1);
    let frame_delay_ms = (1000 / args.fps) as u16;

    let frames_to_render: Vec<u32> = (0..total_anim_frames)
        .step_by(frame_skip as usize)
        .collect();

    log_info!("");
    log_info!("Animation settings:");
    log_info!("  Duration: {} frames per cycle", anim_duration);
    log_info!("  Cycles: {}", args.cycles);
    log_info!("  Total frames: {}", total_anim_frames);
    log_info!("  Target FPS: {} (frame skip: {})", args.fps, frame_skip);
    log_info!("  Frames to render: {}", frames_to_render.len());
    log_info!("  Output size: {}x{}", args.size, args.size);
    log_info!("  Output file: {}", args.output);
    log_info!("");

    // Render frames
    let mut rendered_frames = Vec::new();

    for (i, &frame) in frames_to_render.iter().enumerate() {
        log_print!(
            "\rRendering frame {}/{} (anim frame {})...  ",
            i + 1,
            frames_to_render.len(),
            frame % anim_duration
        );

        // Sample animation (wrap around for cycles)
        let anim_frame = (frame % anim_duration) as f32;
        let pose = animation::sample_animation(&anim, anim_frame);

        // Build scene
        let scene = match scene::SceneGraph::from_blockymodel_with_pose(&model, &pose, None) {
            Ok(s) => s,
            Err(e) => {
                log_error!("\nError building scene at frame {}: {}", frame, e);
                std::process::exit(1);
            }
        };

        // Collect geometry
        let texture_dims = texture.dimensions();
        let faces = collect_body_parts(&scene, Some(texture_dims));

        // Render
        let frame_image = match renderer::render_scene_with_shape_debug(
            &faces,
            &texture,
            &camera,
            args.size,
            args.size,
            args.debug_colors,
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
        "\rRendered {} frames successfully!                              ",
        rendered_frames.len()
    );
    log_info!("");

    // Export GIF
    log_info!("Encoding GIF...");
    match output::export_gif(&rendered_frames, Path::new(&args.output), frame_delay_ms) {
        Ok(()) => {
            log_info!("Successfully saved to: {}", args.output);
        }
        Err(e) => {
            log_error!("Error exporting GIF: {}", e);
            std::process::exit(1);
        }
    }
}
