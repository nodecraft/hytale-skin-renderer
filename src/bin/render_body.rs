use hytale_skin_renderer::*;
use std::path::Path;
use std::sync::Arc;
use std::thread;

fn main() -> Result<()> {
    // Paths
    let assets_dir = Path::new("assets");
    let common_dir = assets_dir.join("Common");

    let model_path = common_dir.join("Characters/Player.blockymodel");
    let anim_path = common_dir.join("Characters/Animations/Default/Idle.blockyanim");
    let skin_config_path = Path::new("skin.json");
    let tint_gradients_path = common_dir.join("TintGradients");
    let fallbacks_path = assets_dir.join("Cosmetics/CharacterCreator/HaircutFallbacks.json");
    let player_texture_path = common_dir.join("Characters/Player_Textures/Player_Greyscale.png");
    let output_path = "all_views_render-{}.png";

    log_info!("Loading cosmetic registry...");
    let registry = Arc::new(cosmetics::CosmeticRegistry::load_from_assets(assets_dir)?);

    let image = image::open(&player_texture_path)
        .map_err(|e| crate::Error::Parse(format!("Failed to load texture: {}", e)))?;
    let texture_dimensions = hytale_skin_renderer::texture::Texture::from_image(image).dimensions();

    log_info!("Initializing body renderer...");
    let renderer = render_pipeline::BodyRenderer::new(
        &model_path,
        &anim_path,
        registry,
        Some(&fallbacks_path),
        texture_dimensions,
    )?;

    log_info!("Applying skin configuration...");
    let renderer = renderer.with_skin_config(&skin_config_path, &tint_gradients_path)?;

    log_info!("Rendering scene...");
    // TODO: Optimize texture loading - load texture once before parallel section and pass to all threads
    // This would require modifying BodyRenderer::render() to accept a pre-loaded Texture
    let (image, image2, image3, image4) = thread::scope(|s| -> Result<_> {
        let t1 = s.spawn(|| {
            renderer.render(
                &camera::PerspectiveCamera::headshot(),
                1024,
                1024,
                &player_texture_path,
            )
        });
        let t2 = s.spawn(|| {
            renderer.render(
                &camera::PerspectiveCamera::isometric_head(),
                1024,
                1024,
                &player_texture_path,
            )
        });
        let t3 = s.spawn(|| {
            renderer.render(
                &camera::PerspectiveCamera::player_bust(),
                1024,
                1024,
                &player_texture_path,
            )
        });
        let t4 = s.spawn(|| {
            renderer.render(
                &camera::Camera::full_body_front(),
                1024,
                1024,
                &player_texture_path,
            )
        });

        // Fail-fast: first error propagates immediately
        Ok((
            t1.join().unwrap()?,
            t2.join().unwrap()?,
            t3.join().unwrap()?,
            t4.join().unwrap()?,
        ))
    })?;

    log_info!("Saving output to {:?}", output_path);
    output::export_png(&image, Path::new(&output_path.replace("{}", "headshot")))?;
    output::export_png(&image2, Path::new(&output_path.replace("{}", "isometric_head")))?;
    output::export_png(&image3, Path::new(&output_path.replace("{}", "player_bust")))?;
    output::export_png(&image4, Path::new(&output_path.replace("{}", "full_body_front")))?;

    log_info!("Done!");
    Ok(())
}
