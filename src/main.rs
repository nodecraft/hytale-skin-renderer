//! CLI entry point for Hytale skin renderer

use hytale_skin_renderer::*;
use std::env;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!(
            "Usage: {} <blockymodel_path> [output_path] [texture_path]",
            args[0]
        );
        eprintln!(
            "Example: {} assets/Common/Characters/Player.blockymodel output.png",
            args[0]
        );
        std::process::exit(1);
    }

    let model_path = PathBuf::from(&args[1]);
    let output_path = if args.len() > 2 {
        PathBuf::from(&args[2])
    } else {
        PathBuf::from("output.png")
    };

    let texture_path = if args.len() > 3 {
        Some(PathBuf::from(&args[3]))
    } else {
        None
    };

    println!("Loading blockymodel from: {:?}", model_path);

    // Parse blockymodel
    let model = match models::parse_blockymodel_from_file(&model_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error parsing blockymodel: {}", e);
            std::process::exit(1);
        }
    };

    println!("Building scene graph...");
    let scene = match scene::SceneGraph::from_blockymodel(&model) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error building scene graph: {}", e);
            std::process::exit(1);
        }
    };

    // Get visible shapes
    let visible_shapes = scene.get_visible_shapes();
    println!("Found {} visible shapes", visible_shapes.len());

    // Generate geometry
    let mut faces = Vec::new();
    for (node, transform) in &visible_shapes {
        if let Some(ref shape) = node.shape {
            let geometry = geometry::generate_geometry(shape, *transform);
            for face in geometry {
                // Pass shape information along with face for texture layout
                faces.push((face, *transform, Some(shape.clone())));
            }
        }
    }
    println!("Generated {} faces", faces.len());

    // Load or create texture
    let texture = if let Some(ref tex_path) = texture_path {
        println!("Loading texture from: {:?}", tex_path);
        match texture::Texture::from_file(tex_path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("Error loading texture: {}", e);
                std::process::exit(1);
            }
        }
    } else {
        println!("Using default white texture");
        let texture_image =
            image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 255, 255, 255]));
        texture::Texture::from_image(image::DynamicImage::ImageRgba8(texture_image))
    };

    // Create camera
    let camera = camera::Camera::default_isometric();

    // Render
    println!("Rendering to {}x{}...", 512, 512);
    let image = match renderer::render_scene(&faces, &texture, &camera, 512, 512) {
        Ok(img) => img,
        Err(e) => {
            eprintln!("Error rendering scene: {}", e);
            std::process::exit(1);
        }
    };

    // Export PNG
    println!("Exporting to: {:?}", output_path);
    match output::export_png(&image, &output_path) {
        Ok(_) => println!("Successfully rendered to {:?}", output_path),
        Err(e) => {
            eprintln!("Error exporting PNG: {}", e);
            std::process::exit(1);
        }
    }
}
