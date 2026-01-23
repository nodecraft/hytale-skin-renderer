//! CLI entry point for Hytale skin renderer

use clap::{Parser, ValueEnum};
use hytale_skin_renderer::*;
use image::imageops::FilterType;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc, Arc,
};
use std::thread;

type CameraHandle = Arc<dyn camera::CameraProjection + Send + Sync>;

/// CLI tool for rendering Hytale skins and animations
#[derive(Parser, Debug)]
#[command(name = "hytale-renderer")]
#[command(about = "Render Hytale skins and animations", long_about = None)]
struct Args {
    /// Pipeline to run (body, gif, webm)
    #[arg(long, value_enum, default_value = "body")]
    pipeline: Pipeline,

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

    /// Output file path or template
    #[arg(short, long)]
    output: Option<String>,

    /// Target FPS for the animation output
    #[arg(long, default_value_t = 30)]
    fps: u32,

    /// Output length in seconds (overrides cycles)
    #[arg(long, value_name = "SECONDS")]
    length_seconds: Option<f32>,

    /// Output image size (width and height)
    #[arg(short, long)]
    size: Option<u32>,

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
    #[arg(long, value_enum)]
    camera: Option<CameraPreset>,

    /// Rendering backend (auto, cpu, gpu)
    #[arg(long, value_enum, default_value = "auto")]
    backend: RenderBackendMode,
}

#[derive(Clone, Debug, ValueEnum)]
enum Pipeline {
    Body,
    Gif,
    Webm,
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

#[derive(Clone, Debug, ValueEnum)]
enum RenderBackendMode {
    Auto,
    Cpu,
    Gpu,
}

#[derive(Clone, Copy, Debug)]
enum AnimationOutput {
    Gif,
    Webm,
}

struct BodyView {
    name: String,
    camera: CameraHandle,
}

fn camera_label(preset: &CameraPreset) -> &'static str {
    match preset {
        CameraPreset::Legacy => "legacy",
        CameraPreset::FullBodyFront => "full_body_front",
        CameraPreset::FrontRight => "front_right",
        CameraPreset::BackRight => "back_right",
        CameraPreset::FrontLeft => "front_left",
        CameraPreset::BackLeft => "back_left",
        CameraPreset::Headshot => "headshot",
        CameraPreset::IsometricHead => "isometric_head",
        CameraPreset::PlayerBust => "player_bust",
    }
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

fn build_body_camera(preset: CameraPreset) -> CameraHandle {
    match preset {
        CameraPreset::Headshot => Arc::new(camera::PerspectiveCamera::headshot()),
        CameraPreset::IsometricHead => Arc::new(camera::PerspectiveCamera::isometric_head()),
        CameraPreset::PlayerBust => Arc::new(camera::PerspectiveCamera::player_bust()),
        CameraPreset::Legacy => Arc::new(camera::Camera::new(
            glam::Vec3::new(80.0, 50.0, 80.0),
            glam::Vec3::new(0.0, 50.0, 0.0),
            160.0,
        )),
        CameraPreset::FullBodyFront => Arc::new(camera::Camera::full_body_front()),
        CameraPreset::FrontRight => Arc::new(camera::Camera::front_right_view()),
        CameraPreset::BackRight => Arc::new(camera::Camera::back_right_view()),
        CameraPreset::FrontLeft => Arc::new(camera::Camera::front_left_view()),
        CameraPreset::BackLeft => Arc::new(camera::Camera::back_left_view()),
    }
}

fn default_body_views() -> Vec<BodyView> {
    vec![
        BodyView {
            name: "headshot".to_string(),
            camera: Arc::new(camera::PerspectiveCamera::headshot()),
        },
        BodyView {
            name: "isometric_head".to_string(),
            camera: Arc::new(camera::PerspectiveCamera::isometric_head()),
        },
        BodyView {
            name: "player_bust".to_string(),
            camera: Arc::new(camera::PerspectiveCamera::player_bust()),
        },
        BodyView {
            name: "front_right".to_string(),
            camera: Arc::new(camera::Camera::front_right_view()),
        },
    ]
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

fn resolve_body_output_path(
    template: &str,
    view_name: &str,
    require_placeholder: bool,
) -> Result<PathBuf> {
    let has_view_placeholder = template.contains("{view}") || template.contains("{}");
    if require_placeholder && !has_view_placeholder {
        return Err(Error::Parse(
            "Output template must include {view} when rendering multiple views".to_string(),
        ));
    }

    let output = if template.contains("{view}") {
        template.replace("{view}", view_name)
    } else if template.contains("{}") {
        template.replace("{}", view_name)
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

fn run_body_pipeline(args: &Args) -> Result<()> {
    let assets_dir = Path::new("assets");
    let asset_provider = asset_provider::resolve_asset_provider();

    let model_path = PathBuf::from(&args.model);
    let anim_path = PathBuf::from(&args.animation);
    let skin_config_path = PathBuf::from(&args.skin_config);
    let tint_gradients_path = PathBuf::from(&args.tint_gradients);
    let fallbacks_path = PathBuf::from(&args.fallbacks);
    let player_texture_path = PathBuf::from(&args.texture);
    let output_template = args
        .output
        .clone()
        .unwrap_or_else(|| "all_views_render-{}.png".to_string());
    let output_size = args.size.unwrap_or(1024).max(1);
    let supersample = args.supersample.max(1);
    let render_size = output_size.checked_mul(supersample).unwrap_or(output_size);
    let render_config = render_config_from_args(args);

    log_info!("=== Hytale Body Renderer ===");
    log_info!("");

    log_info!("Loading cosmetic registry...");
    let registry = Arc::new(cosmetics::CosmeticRegistry::load_from_provider(
        assets_dir,
        asset_provider.as_ref(),
    )?);

    let texture_bytes = asset_provider.read_bytes(&player_texture_path)?;
    let image = image::load_from_memory(&texture_bytes)
        .map_err(|e| Error::Parse(format!("Failed to load texture: {}", e)))?;
    let texture_dimensions = texture::Texture::from_image(image).dimensions();

    log_info!("Initializing body renderer...");
    let renderer = render_pipeline::BodyRenderer::new_with_provider(
        &model_path,
        &anim_path,
        registry,
        Some(&fallbacks_path),
        texture_dimensions,
        Arc::clone(&asset_provider),
    )?;

    let renderer = if let Some(player_id) = &args.skin {
        log_info!("Fetching skin from PlayerDB for {}...", player_id);
        let skin_config = playerdb::fetch_skin_config(player_id)?;
        renderer.with_skin_config_data(skin_config, &tint_gradients_path)?
    } else {
        renderer.with_skin_config(&skin_config_path, &tint_gradients_path)?
    };

    let views = if let Some(camera) = args.camera.clone() {
        vec![BodyView {
            name: camera_label(&camera).to_string(),
            camera: build_body_camera(camera),
        }]
    } else {
        default_body_views()
    };

    let requires_template = views.len() > 1;

    log_info!("Rendering {} view(s)...", views.len());
    log_info!("Output: {}x{}", output_size, output_size);
    if supersample > 1 {
        log_info!(
            "Supersample: {}x (render {}x{})",
            supersample,
            render_size,
            render_size
        );
    }
    log_info!("");

    let rendered = if views.len() == 1 {
        let view = &views[0];
        vec![(
            view.name.clone(),
            renderer.render_with_config(
                view.camera.as_ref(),
                render_size,
                render_size,
                &player_texture_path,
                render_config,
            )?,
        )]
    } else {
        thread::scope(|scope| -> Result<Vec<(String, image::RgbaImage)>> {
            let mut handles = Vec::new();
            for view in &views {
                let camera = Arc::clone(&view.camera);
                let name = view.name.clone();
                let texture_path = player_texture_path.clone();
                let config = render_config;
                let renderer_ref = &renderer;
                handles.push(scope.spawn(move || {
                    renderer_ref
                        .render_with_config(
                            camera.as_ref(),
                            render_size,
                            render_size,
                            &texture_path,
                            config,
                        )
                        .map(|image| (name, image))
                }));
            }

            let mut outputs = Vec::with_capacity(handles.len());
            for handle in handles {
                outputs.push(handle.join().unwrap()?);
            }
            Ok(outputs)
        })?
    };

    for (view_name, image) in rendered {
        let output_path =
            resolve_body_output_path(&output_template, &view_name, requires_template)?;
        ensure_parent_dir(&output_path)?;
        let image = if supersample > 1 {
            image::imageops::resize(&image, output_size, output_size, FilterType::CatmullRom)
        } else {
            image
        };
        log_info!("Saving output to {:?}", output_path);
        output::export_png(&image, &output_path)?;
    }

    log_info!("Done!");
    Ok(())
}

fn run_animation_pipeline(args: &Args, output: AnimationOutput) -> Result<()> {
    let assets_dir = PathBuf::from("assets");
    let asset_provider = asset_provider::resolve_asset_provider();

    let model_path = PathBuf::from(&args.model);
    let skin_config_path = PathBuf::from(&args.skin_config);
    let tint_gradients_path = PathBuf::from(&args.tint_gradients);
    let fallbacks_path = PathBuf::from(&args.fallbacks);
    let player_texture_path = PathBuf::from(&args.texture);
    let output_template = args.output.clone().unwrap_or_else(|| match output {
        AnimationOutput::Gif => "animation.gif".to_string(),
        AnimationOutput::Webm => "idle_animation.webm".to_string(),
    });

    let animations = if let Some(dir) = &args.animations_dir {
        collect_animation_paths(&PathBuf::from(dir), args.recursive)?
    } else {
        vec![PathBuf::from(&args.animation)]
    };

    if animations.is_empty() {
        return Err(Error::Parse("No animations found".to_string()));
    }

    let pipeline_label = match output {
        AnimationOutput::Gif => "GIF",
        AnimationOutput::Webm => "WebM",
    };

    log_info!("=== {} Animation Renderer ===", pipeline_label);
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

    let camera_preset = args.camera.clone().unwrap_or(match output {
        AnimationOutput::Gif => CameraPreset::Legacy,
        AnimationOutput::Webm => CameraPreset::FullBodyFront,
    });
    let camera = Arc::new(build_camera(camera_preset));

    let source_fps = 60u32;
    let fps = args.fps.max(1);
    let frame_skip = (source_fps / fps).max(1);
    let frame_delay_ms = (1000 / fps).max(1) as u16;
    let output_size = args.size.unwrap_or(512).max(1);
    let supersample = args.supersample.max(1);
    let render_size = output_size.checked_mul(supersample).unwrap_or(output_size);
    let render_config = render_config_from_args(args);
    let worker_count = resolve_workers(args.workers);
    let encode_workers = args.encode_workers;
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
        let output_fps = (1000u32 / frame_delay_ms as u32).max(1);

        log_info!("");
        log_info!("Animation duration: {} frames", animation_duration);
        log_info!("Output fps: {}", output_fps);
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

                        let frame_image = match renderer::render_scene_tinted_with_config(
                            &renderer.faces,
                            &base_texture,
                            camera.as_ref(),
                            render_size,
                            render_size,
                            &renderer.tint_config,
                            render_config,
                        ) {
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
            "\rRendered {} frames successfully!                    ",
            rendered_frames.len()
        );
        log_info!("");

        match output {
            AnimationOutput::Gif => {
                log_info!("Encoding GIF to {:?}...", output_path);
                output::export_gif_auto(
                    rendered_frames,
                    &output_path,
                    frame_delay_ms,
                    encode_workers,
                )?;
            }
            AnimationOutput::Webm => {
                log_info!("Encoding WebM to {:?}...", output_path);
                output::export_webm_with_threads(
                    rendered_frames,
                    &output_path,
                    output_fps,
                    encode_workers,
                )?;
            }
        }
        log_info!("Done!");
        log_info!("");
    }

    Ok(())
}

fn render_config_from_args(args: &Args) -> renderer::RenderConfig {
    let mut config = renderer::RenderConfig::default();
    config.backend = match args.backend {
        RenderBackendMode::Auto => renderer::RenderBackend::Auto,
        RenderBackendMode::Cpu => renderer::RenderBackend::Cpu,
        RenderBackendMode::Gpu => renderer::RenderBackend::Gpu,
    };
    config
}

fn main() -> Result<()> {
    let args = Args::parse();
    match args.pipeline {
        Pipeline::Body => run_body_pipeline(&args),
        Pipeline::Gif => run_animation_pipeline(&args, AnimationOutput::Gif),
        Pipeline::Webm => run_animation_pipeline(&args, AnimationOutput::Webm),
    }
}
