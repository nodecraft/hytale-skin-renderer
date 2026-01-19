//! Test script to render body parts from Player.blockymodel with animation pose

use hytale_skin_renderer::*;
use std::path::Path;

/// Extended face tuple that includes node name for tint mapping
type TintedFace = (
    geometry::Face,
    glam::Mat4,
    Option<models::Shape>,
    Option<String>,
);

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

fn collect_all_shapes_from_node_tinted(
    node: &scene::SceneNode,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    depth: usize,
) {
    if let Some(ref shape) = node.shape {
        if shape.visible {
            let geometry = geometry::generate_geometry(shape, node.transform);

            for face in geometry {
                // Pass shape information along with face for texture layout and node name for tinting
                faces.push((
                    face,
                    node.transform,
                    Some(shape.clone()),
                    Some(node.name.clone()),
                ));
            }
            shapes.push(shape.clone());
        }
    }

    // Recursively collect from children
    for child in &node.children {
        collect_all_shapes_from_node_tinted(child, faces, shapes, depth + 1);
    }
}

fn add_single_shape_tinted(
    node: &scene::SceneNode,
    name: &str,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
) {
    if let Some(ref shape) = node.shape {
        if shape.visible {
            let geometry = geometry::generate_geometry(shape, node.transform);
            let face_count = geometry.len();
            for face in geometry {
                faces.push((
                    face,
                    node.transform,
                    Some(shape.clone()),
                    Some(name.to_string()),
                ));
            }
            shapes.push(shape.clone());
            println!("  Added {} faces from {} shape", face_count, name);
        }
    }
}

fn main() {
    let model_path = Path::new("assets/Common/Characters/Player.blockymodel");
    let anim_path = Path::new("assets/Common/Characters/Animations/Default/Idle.blockyanim");

    println!("Loading blockymodel from: {:?}", model_path);

    // Parse blockymodel
    let model = match models::parse_blockymodel_from_file(model_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error parsing blockymodel: {}", e);
            std::process::exit(1);
        }
    };

    // Load animation file
    println!("Loading animation from: {:?}", anim_path);
    let anim = match models::parse_blockyanim_from_file(anim_path) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error parsing animation: {}", e);
            std::process::exit(1);
        }
    };

    // Sample animation at frame 0 to get the idle pose
    println!("Sampling animation at frame 0...");
    let pose = animation::sample_animation(&anim, 0.0);
    println!("  Pose data for {} nodes", pose.node_poses.len());

    // Build scene graph with animation pose (no joint spacing needed!)
    println!("Building scene graph with pose...");
    let scene = match scene::SceneGraph::from_blockymodel_with_pose(&model, &pose, None) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error building scene graph: {}", e);
            std::process::exit(1);
        }
    };

    // Find body part nodes
    println!("Searching for body part nodes...");
    let pelvis_node = find_node_by_name(&scene.nodes, "Pelvis");
    let belly_node = find_node_by_name(&scene.nodes, "Belly");
    let chest_node = find_node_by_name(&scene.nodes, "Chest");
    let r_thigh_node = find_node_by_name(&scene.nodes, "R-Thigh");
    let l_thigh_node = find_node_by_name(&scene.nodes, "L-Thigh");
    let r_arm_node = find_node_by_name(&scene.nodes, "R-Arm");
    let l_arm_node = find_node_by_name(&scene.nodes, "L-Arm");
    let head_node = find_node_by_name(&scene.nodes, "Head");
    let neck_node = find_node_by_name(&scene.nodes, "Neck");
    let l_eyelid_node = find_node_by_name(&scene.nodes, "L-Eyelid");
    let r_eyelid_node = find_node_by_name(&scene.nodes, "R-Eyelid");
    let l_eyelid_bot_node = find_node_by_name(&scene.nodes, "L-Eyelid-Bot");
    let r_eyelid_bot_node = find_node_by_name(&scene.nodes, "R-Eyelid-Bot");

    if pelvis_node.is_none() {
        eprintln!("Pelvis node not found!");
        std::process::exit(1);
    }

    // Load skin configuration
    let skin_path = Path::new("skin.json");
    let skin_config = skin::SkinConfig::from_file(skin_path).ok();

    // Load tint gradients based on skin config
    let tint_base_path = Path::new("assets/Common/TintGradients");
    let tint_config = if let Some(ref config) = skin_config {
        println!("Loaded skin.json, resolving tint gradients...");
        let resolved = skin::ResolvedTints::from_skin_config(config, tint_base_path);

        let skin_tint =
            texture::TintGradient::from_file(&resolved.skin_tone).unwrap_or_else(|_| {
                println!("  Warning: Could not load skin tone gradient, using identity");
                texture::TintGradient::identity()
            });
        println!("  Loaded skin tint from: {:?}", resolved.skin_tone);

        let eye_tint = resolved.eye_color.as_ref().and_then(|path| {
            texture::TintGradient::from_file(path).ok().map(|t| {
                println!("  Loaded eye tint from: {:?}", path);
                t
            })
        });

        let hair_tint = resolved.hair_color.as_ref().and_then(|path| {
            texture::TintGradient::from_file(path).ok().map(|t| {
                println!("  Loaded hair tint from: {:?}", path);
                t
            })
        });

        let underwear_tint = resolved.underwear_color.as_ref().and_then(|path| {
            texture::TintGradient::from_file(path).ok().map(|t| {
                println!("  Loaded underwear tint from: {:?}", path);
                t
            })
        });

        let mut tint_config = renderer::TintConfig {
            skin: skin_tint,
            eyes: eye_tint,
            hair: hair_tint,
            underwear: None,
            luminance_threshold: 100.0,
        };

        // Apply brightness automatically via with_underwear method
        if let Some(underwear) = underwear_tint {
            tint_config = tint_config.with_underwear(underwear);
        }

        tint_config
    } else {
        println!("No skin.json found, using identity tint (no color change)");
        renderer::TintConfig::default()
    };

    // Collect geometry with node names for tint mapping
    let mut faces: Vec<TintedFace> = Vec::new();
    let mut shapes = Vec::new();

    // Add pelvis shape only (not recursively - we don't want Belly/Chest/Head)
    if let Some(node) = pelvis_node {
        println!("Found Pelvis node: {}", node.id);
        add_single_shape_tinted(node, "Pelvis", &mut faces, &mut shapes);
    }

    // Add belly shape only (not recursively - we don't want Chest/Head)
    if let Some(node) = belly_node {
        println!("Found Belly node: {}", node.id);
        add_single_shape_tinted(node, "Belly", &mut faces, &mut shapes);
    }

    // Add chest shape only (not recursively - we don't want Head/Arms yet)
    if let Some(node) = chest_node {
        println!("Found Chest node: {}", node.id);
        add_single_shape_tinted(node, "Chest", &mut faces, &mut shapes);
    }

    // Add R-Thigh and all its children (R-Calf, R-Foot)
    if let Some(node) = r_thigh_node {
        println!("Found R-Thigh node: {}", node.id);
        let before_count = faces.len();
        collect_all_shapes_from_node_tinted(node, &mut faces, &mut shapes, 0);
        println!(
            "  Collected {} faces from R-Thigh and children",
            faces.len() - before_count
        );
    }

    // Add L-Thigh and all its children (L-Calf, L-Foot)
    if let Some(node) = l_thigh_node {
        println!("Found L-Thigh node: {}", node.id);
        let before_count = faces.len();
        collect_all_shapes_from_node_tinted(node, &mut faces, &mut shapes, 0);
        println!(
            "  Collected {} faces from L-Thigh and children",
            faces.len() - before_count
        );
    }

    // Add R-Arm and all its children (R-Forearm, R-Hand)
    if let Some(node) = r_arm_node {
        println!("Found R-Arm node: {}", node.id);
        let before_count = faces.len();
        collect_all_shapes_from_node_tinted(node, &mut faces, &mut shapes, 0);
        println!(
            "  Collected {} faces from R-Arm and children",
            faces.len() - before_count
        );
    }

    // Add L-Arm and all its children (L-Forearm, L-Hand)
    if let Some(node) = l_arm_node {
        println!("Found L-Arm node: {}", node.id);
        let before_count = faces.len();
        collect_all_shapes_from_node_tinted(node, &mut faces, &mut shapes, 0);
        println!(
            "  Collected {} faces from L-Arm and children",
            faces.len() - before_count
        );
    }

    // Add Head shape only (not recursively - we'll add specific face parts separately)
    if let Some(node) = head_node {
        println!("Found Head node: {}", node.id);
        add_single_shape_tinted(node, "Head", &mut faces, &mut shapes);
    }

    // Add Neck shape only
    if let Some(node) = neck_node {
        println!("Found Neck node: {}", node.id);
        add_single_shape_tinted(node, "Neck", &mut faces, &mut shapes);
    }

    // Add Eyelids (quads - 1 face each)
    for (name, node_opt) in [
        ("L-Eyelid", l_eyelid_node),
        ("R-Eyelid", r_eyelid_node),
        ("L-Eyelid-Bot", l_eyelid_bot_node),
        ("R-Eyelid-Bot", r_eyelid_bot_node),
    ] {
        if let Some(node) = node_opt {
            println!("Found {} node: {}", name, node.id);
            add_single_shape_tinted(node, name, &mut faces, &mut shapes);
        }
    }

    println!("Total faces collected: {}", faces.len());

    // Try to load texture, or use default
    let texture = if let Ok(tex) = texture::Texture::from_file(Path::new(
        "assets/Common/Characters/Player_Textures/Player_Greyscale.png",
    )) {
        println!("Loaded texture: Player_Greyscale.png");
        tex
    } else {
        println!("Could not load texture, using default white texture");
        // Create a default white texture (256x256 should cover the texture coordinates)
        let texture_image =
            image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 255, 255, 255]));
        texture::Texture::from_image(image::DynamicImage::ImageRgba8(texture_image))
    };

    // Create camera to show full body (centered for head to feet)
    let camera = camera::Camera::new(
        glam::Vec3::new(80.0, 50.0, 80.0), // Position further back and higher
        glam::Vec3::new(0.0, 50.0, 0.0),   // Look at body center (roughly mid-chest height)
        160.0,                             // Larger ortho size to fit full body with head
    );

    // Render with textures and tinting
    println!("Rendering body with tinted textures (512x512)...");
    let image =
        match renderer::render_scene_tinted(&faces, &texture, &camera, 512, 512, &tint_config) {
            Ok(img) => img,
            Err(e) => {
                eprintln!("Error rendering scene: {}", e);
                std::process::exit(1);
            }
        };

    // Export PNG
    let output_path = Path::new("pelvis_legs_render.png");
    println!("Exporting to: {:?}", output_path);
    match output::export_png(&image, output_path) {
        Ok(_) => println!(
            "Successfully rendered belly, pelvis and legs to {:?}",
            output_path
        ),
        Err(e) => {
            eprintln!("Error exporting PNG: {}", e);
            std::process::exit(1);
        }
    }
}
