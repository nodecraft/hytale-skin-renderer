//! CLI tool for rendering animations to GIF
//!
//! Usage:
//!   render-gif --model <MODEL> --animation <ANIM> [OPTIONS]
//!
//! Examples:
//!   render-gif -m Player.blockymodel -a Idle.blockyanim -c 2 -o idle.gif
//!   render-gif --model Player.blockymodel --animation Walk.blockyanim --cycles 3 --fps 30

use clap::{Parser, ValueEnum};
use hytale_skin_renderer::*;
use image::imageops::FilterType;
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc, Arc,
};
use std::thread;

/// CLI tool for rendering Hytale animations to GIF
#[derive(Parser, Debug)]
#[command(name = "render-gif")]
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

    /// Output length in seconds (overrides cycles)
    #[arg(long, value_name = "SECONDS")]
    length_seconds: Option<f32>,

    /// Output image size (width and height)
    #[arg(short, long, default_value_t = 512)]
    size: u32,

    /// Supersampling factor (renders larger then downsamples)
    #[arg(long, default_value_t = 1)]
    supersample: u32,

    /// Number of worker threads (0 = auto)
    #[arg(long, default_value_t = 0)]
    workers: usize,

    /// Camera preset to use for rendering
    #[arg(long, value_enum, default_value = "legacy")]
    camera: CameraPreset,

    /// Use debug colors instead of textures
    #[arg(long)]
    debug_colors: bool,

    /// Path to texture file (optional, uses default if not specified)
    #[arg(short, long)]
    texture: Option<String>,
}

#[derive(Clone, Debug, ValueEnum)]
enum CameraPreset {
    Legacy,
    FullBodyFront,
    FrontRight,
    BackRight,
    FrontLeft,
    BackLeft,
    Headshot,
    IsometricHead,
    PlayerBust,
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

fn build_camera(preset: CameraPreset) -> camera::Camera {
    match preset {
        CameraPreset::Legacy => camera::Camera::new(
            glam::Vec3::new(80.0, 50.0, 80.0),
            glam::Vec3::new(0.0, 50.0, 0.0),
            160.0,
        ),
        CameraPreset::FullBodyFront => camera::Camera::full_body_front(),
        CameraPreset::FrontRight => camera::Camera::front_right_view(),
        CameraPreset::BackRight => camera::Camera::back_right_view(),
        CameraPreset::FrontLeft => camera::Camera::front_left_view(),
        CameraPreset::BackLeft => camera::Camera::back_left_view(),
        CameraPreset::Headshot => camera::Camera::headshot(),
        CameraPreset::IsometricHead => camera::Camera::isometric_head(),
        CameraPreset::PlayerBust => camera::Camera::player_bust(),
    }
}

fn resolve_workers(requested: usize) -> usize {
    let available = thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1);
    let auto = (available / 2).max(1);
    if requested == 0 {
        auto
    } else {
        requested.max(1)
    }
}

fn main() {
    let args = Args::parse();

    log_info!("=== Hytale GIF Renderer ===");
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
    let camera = build_camera(args.camera.clone());

    // Calculate frames to render
    let anim_duration = anim.duration.max(1);
    let cycles = args.cycles.max(1);
    let total_anim_frames = anim_duration * cycles;

    // Calculate frame skip to achieve target FPS
    // Hytale animations are 60 FPS, so skip frames to get target FPS
    let source_fps = 60u32;
    let fps = args.fps.max(1);
    let frame_skip = (source_fps / fps).max(1);
    let frame_delay_ms = (1000 / fps).max(1) as u16;
    let length_seconds = args.length_seconds.unwrap_or(0.0).max(0.0);
    let (total_output_frames, uses_length_override) = if length_seconds > 0.0 {
        let total_frames = (length_seconds * fps as f32).round().max(1.0) as u32;
        (total_frames, true)
    } else {
        let total_frames = (total_anim_frames + frame_skip - 1) / frame_skip;
        (total_frames.max(1), false)
    };

    log_info!("");
    log_info!("Animation settings:");
    log_info!("  Duration: {} frames per cycle", anim_duration);
    log_info!("  Target FPS: {} (frame skip: {})", fps, frame_skip);
    if uses_length_override {
        log_info!("  Output length: {:.2}s", length_seconds);
    } else {
        log_info!("  Cycles: {}", cycles);
        log_info!("  Total frames: {}", total_anim_frames);
    }
    let output_size = args.size;
    let debug_colors = args.debug_colors;
    let supersample = args.supersample.max(1);
    let render_size = output_size.checked_mul(supersample).unwrap_or(output_size);
    let worker_count = resolve_workers(args.workers);
    log_info!("  Frames to render: {}", total_output_frames);
    log_info!("  Output size: {}x{}", output_size, output_size);
    if supersample > 1 {
        log_info!(
            "  Supersample: {}x (render {}x{})",
            supersample,
            render_size,
            render_size
        );
    }
    log_info!("  Workers: {}", worker_count);
    log_info!("  Output file: {}", args.output);
    log_info!("");

    // Render frames
    let total_output_frames_usize = total_output_frames as usize;
    let mut rendered_frames = vec![None; total_output_frames_usize];
    let (tx, rx) = mpsc::channel::<std::result::Result<(u32, image::RgbaImage), (u32, Error)>>();
    let next_frame = AtomicU32::new(0);
    let error_flag = AtomicBool::new(false);
    let model = Arc::new(model);
    let anim = Arc::new(anim);
    let texture = Arc::new(texture);
    let texture_dims = texture.dimensions();
    let camera = &camera;

    thread::scope(|scope| {
        for _ in 0..worker_count {
            let tx = tx.clone();
            let next_frame = &next_frame;
            let error_flag = &error_flag;
            let model = Arc::clone(&model);
            let anim = Arc::clone(&anim);
            let texture = Arc::clone(&texture);
            scope.spawn(move || loop {
                if error_flag.load(Ordering::Relaxed) {
                    break;
                }
                let index = next_frame.fetch_add(1, Ordering::SeqCst);
                if index >= total_output_frames {
                    break;
                }

                let animation_frame = if uses_length_override {
                    (index as f32) * (source_fps as f32 / fps as f32)
                } else {
                    (index * frame_skip) as f32
                };
                let anim_frame = (animation_frame % anim_duration as f32).max(0.0);

                let pose = animation::sample_animation(&anim, anim_frame);
                let scene = match scene::SceneGraph::from_blockymodel_with_pose(&model, &pose, None)
                {
                    Ok(s) => s,
                    Err(e) => {
                        error_flag.store(true, Ordering::Relaxed);
                        let _ = tx.send(Err((index, e)));
                        break;
                    }
                };

                let faces = collect_body_parts(&scene, Some(texture_dims));
                let frame_image = match renderer::render_scene_with_shape_debug(
                    &faces,
                    texture.as_ref(),
                    camera,
                    render_size,
                    render_size,
                    debug_colors,
                ) {
                    Ok(img) => img,
                    Err(e) => {
                        error_flag.store(true, Ordering::Relaxed);
                        let _ = tx.send(Err((index, e)));
                        break;
                    }
                };
                let frame_image = if supersample > 1 {
                    image::imageops::resize(
                        &frame_image,
                        output_size,
                        output_size,
                        FilterType::CatmullRom,
                    )
                } else {
                    frame_image
                };

                if tx.send(Ok((index, frame_image))).is_err() {
                    break;
                }
            });
        }

        drop(tx);

        let mut completed = 0usize;
        while completed < total_output_frames_usize {
            match rx.recv() {
                Ok(Ok((index, frame))) => {
                    rendered_frames[index as usize] = Some(frame);
                    completed += 1;
                    log_print!("\rRendering frame {}/{}...", completed, total_output_frames);
                }
                Ok(Err((index, error))) => {
                    log_error!("\nError rendering frame {}: {}", index, error);
                    std::process::exit(1);
                }
                Err(_) => {
                    log_error!("\nFrame worker channel closed unexpectedly");
                    std::process::exit(1);
                }
            }
        }
    });

    let rendered_frames: Vec<image::RgbaImage> = rendered_frames
        .into_iter()
        .enumerate()
        .map(|(index, frame)| frame.unwrap_or_else(|| panic!("Missing frame {}", index)))
        .collect();

    log_info!(
        "\rRendered {} frames successfully!                              ",
        rendered_frames.len()
    );
    log_info!("");

    // Export GIF
    log_info!("Encoding GIF...");
    match output::export_gif_owned(rendered_frames, Path::new(&args.output), frame_delay_ms) {
        Ok(()) => {
            log_info!("Successfully saved to: {}", args.output);
        }
        Err(e) => {
            log_error!("Error exporting GIF: {}", e);
            std::process::exit(1);
        }
    }
}
