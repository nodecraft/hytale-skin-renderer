//! Test script to render the pelvis from Player.blockymodel

use hytale_skin_renderer::*;
use std::path::Path;

fn find_node_by_name<'a>(nodes: &'a [scene::SceneNode], name: &str) -> Option<&'a scene::SceneNode> {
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

fn main() {
    let model_path = Path::new("assets/Common/Characters/Player.blockymodel");
    
    println!("Loading blockymodel from: {:?}", model_path);
    
    // Parse blockymodel
    let model = match models::parse_blockymodel_from_file(model_path) {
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
    
    // Find Pelvis node
    println!("Searching for Pelvis node...");
    let pelvis_node = match find_node_by_name(&scene.nodes, "Pelvis") {
        Some(n) => n,
        None => {
            eprintln!("Pelvis node not found!");
            std::process::exit(1);
        }
    };
    
    println!("Found Pelvis node: {}", pelvis_node.id);
    
    // Generate geometry for pelvis
    let mut faces = Vec::new();
    let pelvis_shape = if let Some(ref shape) = pelvis_node.shape {
        println!("Generating geometry for pelvis...");
        let geometry = geometry::generate_geometry(shape, pelvis_node.transform);
        for face in geometry {
            faces.push((face, pelvis_node.transform));
        }
        println!("Generated {} faces", faces.len());
        Some(shape.clone())
    } else {
        eprintln!("Pelvis node has no shape!");
        std::process::exit(1);
    };
    
    // Try to load texture, or use default
    let texture = if let Ok(tex) = texture::Texture::from_file(Path::new("assets/Common/Characters/Player_Textures/Player_Greyscale.png")) {
        println!("Loaded texture: Player_Greyscale.png");
        tex
    } else {
        println!("Could not load texture, using default white texture");
        // Create a default white texture (256x256 should cover the texture coordinates)
        let texture_image = image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 255, 255, 255]));
        texture::Texture::from_image(image::DynamicImage::ImageRgba8(texture_image))
    };
    
    // Create camera focused on pelvis
    let camera = camera::Camera::new(
        glam::Vec3::new(30.0, 60.0, 30.0), // Position above and to the side
        glam::Vec3::new(0.0, 51.0, 0.0),  // Look at pelvis position (y=51)
        40.0, // Ortho size
    );
    
    // Render with debug colors to visualize face directions
    println!("Rendering pelvis with debug colors (512x512)...");
    println!("  Color scheme: Front=Red, Back=Green, Left=Blue, Right=Yellow, Top=Cyan, Bottom=Magenta");
    let image = match renderer::render_scene_with_shape_debug(&faces, &texture, &camera, 512, 512, pelvis_shape.as_ref(), true) {
        Ok(img) => img,
        Err(e) => {
            eprintln!("Error rendering scene: {}", e);
            std::process::exit(1);
        }
    };
    
    // Export PNG
    let output_path = Path::new("pelvis_render.png");
    println!("Exporting to: {:?}", output_path);
    match output::export_png(&image, output_path) {
        Ok(_) => println!("Successfully rendered pelvis to {:?}", output_path),
        Err(e) => {
            eprintln!("Error exporting PNG: {}", e);
            std::process::exit(1);
        }
    }
}
