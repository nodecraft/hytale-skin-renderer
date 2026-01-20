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
    let output_path = Path::new("pelvis_legs_render.png");

    println!("Loading cosmetic registry...");
    let registry = Arc::new(cosmetics::CosmeticRegistry::load_from_assets(assets_dir)?);

    let image = image::open(&player_texture_path)
        .map_err(|e| crate::Error::Parse(format!("Failed to load texture: {}", e)))?;
    let texture_dimensions = hytale_skin_renderer::texture::Texture::from_image(image).dimensions();

    println!("Initializing body renderer...");
    let renderer = render_pipeline::BodyRenderer::new(
        &model_path,
        &anim_path,
        registry,
        Some(&fallbacks_path),
        texture_dimensions,
    )?;

    println!("Applying skin configuration...");
    let renderer = renderer.with_skin_config(&skin_config_path, &tint_gradients_path)?;

    println!("Rendering scene...");
    let camera = camera::Camera::front_right_view();
    let image = renderer.render(&camera, 1024, 1024, &player_texture_path)?;

    println!("Saving output to {:?}", output_path);
    output::export_png(&image, output_path)?;

    println!("Done!");
    Ok(())
}
