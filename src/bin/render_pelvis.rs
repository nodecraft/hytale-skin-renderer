//! Test script to render body parts from Player.blockymodel with animation pose

use hytale_skin_renderer::*;
use std::path::Path;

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
    faces: &mut Vec<(geometry::Face, glam::Mat4, Option<crate::models::Shape>)>,
    shapes: &mut Vec<crate::models::Shape>,
    depth: usize,
) {
    // #region agent log
    use std::fs::OpenOptions;
    use std::io::Write;
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(".cursor/debug.log")
    {
        let _ = writeln!(
            file,
            r#"{{"sessionId":"debug-session","runId":"run1","hypothesisId":"A","location":"render_pelvis.rs:collect_all_shapes_from_node","message":"Collecting node","data":{{"nodeName":"{}","nodeId":"{}","depth":{},"hasShape":{},"childrenCount":{},"transformTranslation":"[{:.2},{:.2},{:.2}]"}},"timestamp":{}}}"#,
            node.name,
            node.id,
            depth,
            node.shape.is_some(),
            node.children.len(),
            node.transform.w_axis.x,
            node.transform.w_axis.y,
            node.transform.w_axis.z,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        );
    }
    // #endregion

    if let Some(ref shape) = node.shape {
        if shape.visible {
            // #region agent log
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(".cursor/debug.log")
            {
                let size = shape.settings.size.unwrap_or(crate::models::Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                });
                let _ = writeln!(
                    file,
                    r#"{{"sessionId":"debug-session","runId":"run1","hypothesisId":"C","location":"render_pelvis.rs:collect_all_shapes_from_node","message":"Generating geometry","data":{{"nodeName":"{}","shapeSize":"[{:.2},{:.2},{:.2}]","shapeOffset":"[{:.2},{:.2},{:.2}]","shapeStretch":"[{:.2},{:.2},{:.2}]"}},"timestamp":{}}}"#,
                    node.name,
                    size.x,
                    size.y,
                    size.z,
                    shape.offset.x,
                    shape.offset.y,
                    shape.offset.z,
                    shape.stretch.x,
                    shape.stretch.y,
                    shape.stretch.z,
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_millis()
                );
            }
            // #endregion

            // #region agent log
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(".cursor/debug.log")
            {
                let transform_pos = node.transform.w_axis.truncate();
                let _ = writeln!(
                    file,
                    r#"{{"sessionId":"debug-session","runId":"run2","hypothesisId":"F","location":"render_pelvis.rs:collect_all_shapes_from_node","message":"Generating geometry with transform","data":{{"nodeName":"{}","transformPos":"[{:.2},{:.2},{:.2}]"}},"timestamp":{}}}"#,
                    node.name,
                    transform_pos.x,
                    transform_pos.y,
                    transform_pos.z,
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_millis()
                );
            }
            // #endregion

            let geometry = geometry::generate_geometry(shape, node.transform);

            // #region agent log
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(".cursor/debug.log")
            {
                let mut first_vertex_pos = String::new();
                let mut center_estimate = String::new();
                if let Some(face) = geometry.first() {
                    if let Some(vertex) = face.vertices.first() {
                        first_vertex_pos = format!(
                            "[{:.2},{:.2},{:.2}]",
                            vertex.position.x, vertex.position.y, vertex.position.z
                        );
                    }
                    // Calculate approximate center from all vertices in first face
                    let mut sum = glam::Vec3::ZERO;
                    let mut count = 0;
                    for vertex in &face.vertices {
                        sum += vertex.position;
                        count += 1;
                    }
                    if count > 0 {
                        let center = sum / count as f32;
                        center_estimate =
                            format!("[{:.2},{:.2},{:.2}]", center.x, center.y, center.z);
                    }
                }
                let _ = writeln!(
                    file,
                    r#"{{"sessionId":"debug-session","runId":"run2","hypothesisId":"G","location":"render_pelvis.rs:collect_all_shapes_from_node","message":"Geometry generated with center","data":{{"nodeName":"{}","faceCount":{},"firstVertexPos":"{}","centerEstimate":"{}","nodeTransformPos":"[{:.2},{:.2},{:.2}]"}},"timestamp":{}}}"#,
                    node.name,
                    geometry.len(),
                    first_vertex_pos,
                    center_estimate,
                    node.transform.w_axis.truncate().x,
                    node.transform.w_axis.truncate().y,
                    node.transform.w_axis.truncate().z,
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_millis()
                );
            }
            // #endregion

            for face in geometry {
                // Pass shape information along with face for texture layout
                faces.push((face, node.transform, Some(shape.clone())));
            }
            shapes.push(shape.clone());
        }
    }

    // Recursively collect from children
    for child in &node.children {
        collect_all_shapes_from_node(child, faces, shapes, depth + 1);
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

    // Find Pelvis, Belly, and thigh nodes
    println!("Searching for Pelvis, Belly, and thigh nodes...");
    let pelvis_node = find_node_by_name(&scene.nodes, "Pelvis");
    let belly_node = find_node_by_name(&scene.nodes, "Belly");
    let r_thigh_node = find_node_by_name(&scene.nodes, "R-Thigh");
    let l_thigh_node = find_node_by_name(&scene.nodes, "L-Thigh");

    if pelvis_node.is_none() {
        eprintln!("Pelvis node not found!");
        std::process::exit(1);
    }

    // Collect geometry: Pelvis and Belly shapes only (not their other children), then thighs with their children
    let mut faces = Vec::new();
    let mut shapes = Vec::new();

    // Add pelvis shape only (not recursively - we don't want Belly/Chest/Head)
    if let Some(node) = pelvis_node {
        println!("Found Pelvis node: {}", node.id);
        if let Some(ref shape) = node.shape {
            if shape.visible {
                let geometry = geometry::generate_geometry(shape, node.transform);
                for face in geometry {
                    faces.push((face, node.transform, Some(shape.clone())));
                }
                shapes.push(shape.clone());
                println!("  Added {} faces from Pelvis shape", 6); // Box has 6 faces
            }
        }
    }

    // Add belly shape only (not recursively - we don't want Chest/Head)
    if let Some(node) = belly_node {
        println!("Found Belly node: {}", node.id);
        if let Some(ref shape) = node.shape {
            if shape.visible {
                let geometry = geometry::generate_geometry(shape, node.transform);
                for face in geometry {
                    faces.push((face, node.transform, Some(shape.clone())));
                }
                shapes.push(shape.clone());
                println!("  Added {} faces from Belly shape", 6); // Box has 6 faces
            }
        }
    }

    // Add R-Thigh and all its children (R-Calf, R-Foot)
    if let Some(node) = r_thigh_node {
        println!("Found R-Thigh node: {}", node.id);
        let before_count = faces.len();
        collect_all_shapes_from_node(node, &mut faces, &mut shapes, 0);
        println!(
            "  Collected {} faces from R-Thigh and children",
            faces.len() - before_count
        );
    }

    // Add L-Thigh and all its children (L-Calf, L-Foot)
    if let Some(node) = l_thigh_node {
        println!("Found L-Thigh node: {}", node.id);
        let before_count = faces.len();
        collect_all_shapes_from_node(node, &mut faces, &mut shapes, 0);
        println!(
            "  Collected {} faces from L-Thigh and children",
            faces.len() - before_count
        );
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

    // Create camera to show belly, pelvis and entire legs
    let camera = camera::Camera::new(
        glam::Vec3::new(60.0, 30.0, 60.0), // Position to see full body parts
        glam::Vec3::new(0.0, 30.0, 0.0), // Look at higher point to center on belly + pelvis + legs
        130.0,                           // Larger ortho size to fit everything in frame
    );

    // Render with debug colors to visualize face directions
    println!("Rendering belly, pelvis and legs with debug colors (512x512)...");
    println!(
        "  Color scheme: Front=Red, Back=Green, Left=Blue, Right=Yellow, Top=Cyan, Bottom=Magenta"
    );
    let image =
        match renderer::render_scene_with_shape_debug(&faces, &texture, &camera, 512, 512, true) {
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
