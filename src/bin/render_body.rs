use hytale_skin_renderer::*;
use std::path::Path;
use std::sync::Arc;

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
    let camera = camera::Camera::front_right_view();
    let image = renderer.render(&camera, 1024, 1024, &player_texture_path)?;
    let camera2 = camera::Camera::back_right_view();
    let image2 = renderer.render(&camera2, 1024, 1024, &player_texture_path)?;
    let camera3 = camera::Camera::front_left_view();
    let image3 = renderer.render(&camera3, 1024, 1024, &player_texture_path)?;
    let camera4 = camera::Camera::back_left_view();
    let image4 = renderer.render(&camera4, 1024, 1024, &player_texture_path)?;

    log_info!("Saving output to {:?}", output_path);
    output::export_png(&image, Path::new(&output_path.replace("{}", "front_right")))?;
    output::export_png(&image2, Path::new(&output_path.replace("{}", "back_right")))?;
    output::export_png(&image3, Path::new(&output_path.replace("{}", "front_left")))?;
    output::export_png(&image4, Path::new(&output_path.replace("{}", "back_left")))?;

    log_info!("Done!");
    Ok(())
}
