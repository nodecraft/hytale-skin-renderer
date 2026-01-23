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
use std::path::{Path, PathBuf};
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

    /// Path to a folder containing blockyanim files (overrides --animation)
    #[arg(long)]
    animations_dir: Option<String>,

    /// Recursively search animations directory
    #[arg(long)]
    recursive: bool,

    /// Path to skin configuration JSON
    #[arg(long, default_value = "skin.json")]
    skin_config: String,

    /// Player username or UUID to fetch skin from PlayerDB
    #[arg(long)]
    skin: Option<String>,

    /// Path to tint gradients folder
    #[arg(long, default_value = "assets/Common/TintGradients")]
    tint_gradients: String,

    /// Path to haircut fallbacks JSON
    #[arg(
        long,
        default_value = "assets/Cosmetics/CharacterCreator/HaircutFallbacks.json"
    )]
    fallbacks: String,

    /// Path to base texture file
    #[arg(
        short,
        long,
        default_value = "assets/Common/Characters/Player_Textures/Player_Greyscale.png"
    )]
    texture: String,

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

    /// Number of encoder threads (0 = ffmpeg default)
    #[arg(long, default_value_t = 0)]
    encode_workers: u32,

    /// Number of animation cycles to render
    #[arg(short, long, default_value_t = 1)]
    cycles: u32,

    /// Camera preset to use for rendering
    #[arg(long, value_enum, default_value = "legacy")]
    camera: CameraPreset,

    /// Use debug colors instead of textures
    #[arg(long)]
    debug_colors: bool,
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

fn collect_animation_paths(dir: &PathBuf, recursive: bool) -> Result<Vec<PathBuf>> {
    let mut animations = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(Error::Io)?;

    for entry in entries {
        let entry = entry.map_err(Error::Io)?;
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                animations.extend(collect_animation_paths(&path, recursive)?);
            }
            continue;
        }

        let is_blockyanim = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("blockyanim"))
            .unwrap_or(false);

        if is_blockyanim {
            animations.push(path);
        }
    }

    animations.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    Ok(animations)
}

fn resolve_output_path(
    template: &str,
    anim_name: &str,
    require_placeholder: bool,
) -> Result<PathBuf> {
    if require_placeholder && !template.contains("{anim_name}") {
        return Err(Error::Parse(
            "Output template must include {anim_name} when using --animations-dir".to_string(),
        ));
    }

    let output = if template.contains("{anim_name}") {
        template.replace("{anim_name}", anim_name)
    } else {
        template.to_string()
    };

    Ok(PathBuf::from(output))
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(Error::Io)?;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    let assets_dir = PathBuf::from("assets");
    let asset_provider = asset_provider::resolve_asset_provider();

    let model_path = PathBuf::from(&args.model);
    let skin_config_path = PathBuf::from(&args.skin_config);
    let tint_gradients_path = PathBuf::from(&args.tint_gradients);
    let fallbacks_path = PathBuf::from(&args.fallbacks);
    let player_texture_path = PathBuf::from(&args.texture);
    let output_template = args.output.clone();

    let animations = if let Some(dir) = &args.animations_dir {
        collect_animation_paths(&PathBuf::from(dir), args.recursive)?
    } else {
        vec![PathBuf::from(&args.animation)]
    };

    if animations.is_empty() {
        return Err(Error::Parse("No animations found".to_string()));
    }

    log_info!("=== Hytale GIF Renderer ===");
    log_info!("");

    log_info!("Loading cosmetic registry...");
    let registry = Arc::new(cosmetics::CosmeticRegistry::load_from_provider(
        &assets_dir,
        asset_provider.as_ref(),
    )?);

    let texture_bytes = asset_provider.read_bytes(&player_texture_path)?;
    let image = image::load_from_memory(&texture_bytes)
        .map_err(|e| Error::Parse(format!("Failed to load texture: {}", e)))?;
    let texture_dimensions = texture::Texture::from_image(image).dimensions();

    let skin_override = if let Some(player_id) = &args.skin {
        log_info!("Fetching skin from PlayerDB for {}...", player_id);
        Some(playerdb::fetch_skin_config(player_id)?)
    } else {
        None
    };

    let camera = Arc::new(build_camera(args.camera.clone()));

    let source_fps = 60u32;
    let fps = args.fps.max(1);
    let frame_skip = (source_fps / fps).max(1);
    let frame_delay_ms = (1000 / fps).max(1) as u16;
    let output_size = args.size;
    let supersample = args.supersample.max(1);
    let render_size = output_size.checked_mul(supersample).unwrap_or(output_size);
    let worker_count = resolve_workers(args.workers);
    let encode_workers = args.encode_workers;
    let debug_colors = args.debug_colors;
    let batch_mode = args.animations_dir.is_some();

    if batch_mode {
        log_info!("Batch rendering {} animations...", animations.len());
        log_info!("");
    }

    for (index, anim_path) in animations.iter().enumerate() {
        let anim_name = anim_path
            .file_stem()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::Parse("Invalid animation filename".to_string()))?;
        let output_path = resolve_output_path(&output_template, anim_name, batch_mode)?;
        ensure_parent_dir(&output_path)?;

        if batch_mode {
            log_info!(
                "Rendering {} ({}/{})...",
                anim_name,
                index + 1,
                animations.len()
            );
        }

        log_info!("Loading animation metadata from {:?}...", anim_path);
        let animation_bytes = asset_provider.read_bytes(anim_path)?;
        let animation = models::parse_blockyanim_from_bytes(&animation_bytes)
            .map_err(|e| Error::Parse(e.to_string()))?;

        let animation_duration = animation.duration.max(1);
        let cycles = args.cycles.max(1);
        let total_anim_frames = animation_duration * cycles;
        let length_seconds = args.length_seconds.unwrap_or(0.0).max(0.0);
        let (total_output_frames, uses_length_override) = if length_seconds > 0.0 {
            let total_frames = (length_seconds * fps as f32).round().max(1.0) as u32;
            (total_frames, true)
        } else {
            let total_frames = (total_anim_frames + frame_skip - 1) / frame_skip;
            (total_frames.max(1), false)
        };

        log_info!("");
        log_info!("Animation duration: {} frames", animation_duration);
        log_info!("Output fps: {}", fps);
        if uses_length_override {
            log_info!("Output length: {:.2}s (overrides cycles)", length_seconds);
        } else {
            log_info!("Cycles: {}", cycles);
            log_info!("Rendering every {}th frame", frame_skip);
        }
        log_info!(
            "Output: {}x{} @ ~{}fps",
            output_size,
            output_size,
            1000 / frame_delay_ms
        );
        log_info!("Output frames: {}", total_output_frames);
        log_info!("Output file: {:?}", output_path);
        if supersample > 1 {
            log_info!(
                "Supersample: {}x (render {}x{})",
                supersample,
                render_size,
                render_size
            );
        }
        log_info!("Workers: {}", worker_count);
        log_info!("Encoder workers: {}", encode_workers);
        log_info!("");

        let total_output_frames_usize = total_output_frames as usize;
        let mut rendered_frames = vec![None; total_output_frames_usize];
        let (tx, rx) =
            mpsc::channel::<std::result::Result<(u32, image::RgbaImage), (u32, Error)>>();
        let next_frame = AtomicU32::new(0);
        let error_flag = AtomicBool::new(false);
        let mut render_error: Option<Error> = None;

        let anim_path = anim_path.clone();

        thread::scope(|scope| {
            for _ in 0..worker_count {
                let tx = tx.clone();
                let next_frame = &next_frame;
                let error_flag = &error_flag;
                let registry = Arc::clone(&registry);
                let asset_provider = Arc::clone(&asset_provider);
                let model_path = model_path.clone();
                let anim_path = anim_path.clone();
                let fallbacks_path = fallbacks_path.clone();
                let skin_config_path = skin_config_path.clone();
                let tint_gradients_path = tint_gradients_path.clone();
                let player_texture_path = player_texture_path.clone();
                let camera = Arc::clone(&camera);
                let skin_override = skin_override.clone();

                scope.spawn(move || {
                    let renderer = match render_pipeline::BodyRenderer::new_with_provider(
                        &model_path,
                        &anim_path,
                        registry,
                        Some(&fallbacks_path),
                        texture_dimensions,
                        Arc::clone(&asset_provider),
                    ) {
                        Ok(renderer) => renderer,
                        Err(error) => {
                            error_flag.store(true, Ordering::Relaxed);
                            let _ = tx.send(Err((0, error)));
                            return;
                        }
                    };

                    let mut renderer = if let Some(skin_config) = skin_override {
                        match renderer.with_skin_config_data(skin_config, &tint_gradients_path) {
                            Ok(renderer) => renderer,
                            Err(error) => {
                                error_flag.store(true, Ordering::Relaxed);
                                let _ = tx.send(Err((0, error)));
                                return;
                            }
                        }
                    } else {
                        match renderer.with_skin_config(&skin_config_path, &tint_gradients_path) {
                            Ok(renderer) => renderer,
                            Err(error) => {
                                error_flag.store(true, Ordering::Relaxed);
                                let _ = tx.send(Err((0, error)));
                                return;
                            }
                        }
                    };

                    let base_texture_bytes = match asset_provider.read_bytes(&player_texture_path) {
                        Ok(bytes) => bytes,
                        Err(error) => {
                            error_flag.store(true, Ordering::Relaxed);
                            let _ = tx.send(Err((0, error)));
                            return;
                        }
                    };
                    let base_texture = match texture::Texture::from_bytes(&base_texture_bytes) {
                        Ok(texture) => texture,
                        Err(error) => {
                            error_flag.store(true, Ordering::Relaxed);
                            let _ = tx.send(Err((0, error)));
                            return;
                        }
                    };

                    loop {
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

                        if let Err(error) = renderer.set_animation_frame(animation_frame) {
                            error_flag.store(true, Ordering::Relaxed);
                            let _ = tx.send(Err((index, error)));
                            break;
                        }

                        let frame_image = if debug_colors {
                            renderer::render_scene_with_shape_debug(
                                &renderer.faces,
                                &base_texture,
                                camera.as_ref(),
                                render_size,
                                render_size,
                                true,
                            )
                        } else {
                            renderer::render_scene_tinted(
                                &renderer.faces,
                                &base_texture,
                                camera.as_ref(),
                                render_size,
                                render_size,
                                &renderer.tint_config,
                            )
                        };

                        let frame_image = match frame_image {
                            Ok(image) => image,
                            Err(error) => {
                                error_flag.store(true, Ordering::Relaxed);
                                let _ = tx.send(Err((index, error)));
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
                        error_flag.store(true, Ordering::Relaxed);
                        render_error = Some(error);
                        log_error!(
                            "\nError rendering frame {}: {}",
                            index,
                            render_error.as_ref().unwrap()
                        );
                        break;
                    }
                    Err(_) => {
                        error_flag.store(true, Ordering::Relaxed);
                        render_error = Some(Error::Parse(
                            "Frame worker channel closed unexpectedly".to_string(),
                        ));
                        log_error!(
                            "\nError rendering frames: {}",
                            render_error.as_ref().unwrap()
                        );
                        break;
                    }
                }
            }
        });

        if let Some(error) = render_error {
            return Err(error);
        }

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

        log_info!("Encoding GIF to {:?}...", output_path);
        output::export_gif_auto(
            rendered_frames,
            &output_path,
            frame_delay_ms,
            encode_workers,
        )?;
        log_info!("Done!");
        log_info!("");
    }

    Ok(())
}
