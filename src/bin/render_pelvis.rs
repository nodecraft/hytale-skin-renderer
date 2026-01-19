use hytale_skin_renderer::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

/// Extended face tuple that includes node name for tint mapping and specific texture/tint
type TintedFace = (
    geometry::Face,
    glam::Mat4,
    Option<models::Shape>,
    Option<String>,
    Option<Arc<texture::Texture>>,
    Option<Arc<texture::TintGradient>>,
);

#[derive(serde::Deserialize, Debug, Clone)]
struct CosmeticDefinition {
    #[serde(rename = "Id")]
    id: String,
    #[serde(rename = "Model")]
    model: String,
    #[serde(rename = "GreyscaleTexture")]
    texture: String,
    #[serde(rename = "GradientSet")]
    gradient_set: Option<String>,
}

type CosmeticRegistry = HashMap<String, CosmeticDefinition>;

fn load_cosmetic_registry() -> CosmeticRegistry {
    let mut registry = HashMap::new();
    let files = [
        "assets/Cosmetics/CharacterCreator/Faces.json",
        "assets/Cosmetics/CharacterCreator/Eyes.json",
        "assets/Cosmetics/CharacterCreator/Eyebrows.json",
        "assets/Cosmetics/CharacterCreator/Mouths.json",
        "assets/Cosmetics/CharacterCreator/Ears.json",
    ];

    for path in files {
        if let Ok(file) = File::open(path) {
            let reader = BufReader::new(file);
            if let Ok(cosmetics) = serde_json::from_reader::<_, Vec<CosmeticDefinition>>(reader) {
                for cosmetic in cosmetics {
                    registry.insert(cosmetic.id.clone(), cosmetic);
                }
            }
        }
    }
    registry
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

fn collect_all_shapes_from_node_tinted(
    node: &scene::SceneNode,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
) {
    // Filter out default lids if we are applying cosmetics (heuristic: cosmetics usually replace these)
    let skip_nodes = ["L-Eyelid", "R-Eyelid", "L-Eyelid-Bot", "R-Eyelid-Bot"];
    if skip_nodes.contains(&node.name.as_str()) {
        return;
    }

    if let Some(ref shape) = node.shape {
        if shape.visible {
            let geometry = geometry::generate_geometry(shape, node.transform);

            for face in geometry {
                faces.push((
                    face,
                    node.transform,
                    Some(shape.clone()),
                    Some(node.name.clone()),
                    None,
                    None,
                ));
            }
            shapes.push(shape.clone());
        }
    }

    // Recursively collect from children
    for child in &node.children {
        collect_all_shapes_from_node_tinted(child, faces, shapes);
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
            for face in geometry {
                faces.push((
                    face,
                    node.transform,
                    Some(shape.clone()),
                    Some(name.to_string()),
                    None,
                    None,
                ));
            }
            shapes.push(shape.clone());
        }
    }
}

fn load_and_attach_cosmetic(
    cosmetic_id: &str,
    registry: &CosmeticRegistry,
    scene: &scene::SceneGraph,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    tint_config: &renderer::TintConfig,
) {
    if let Some(def) = registry.get(cosmetic_id) {
        println!("Loading cosmetic: {} (model: {})", cosmetic_id, def.model);
        let model_path = Path::new("assets/Common").join(&def.model);

        if let Ok(model) = models::parse_blockymodel_from_file(&model_path) {
            println!("  Found model file, attaching to scene...");
            let texture_path = Path::new("assets/Common").join(&def.texture);
            let texture = texture::Texture::from_file(&texture_path)
                .ok()
                .map(Arc::new);

            let tint = match def.gradient_set.as_deref() {
                Some("Skin") => Some(Arc::new(tint_config.skin.clone())),
                Some("Hair") => tint_config.hair.as_ref().map(|t| Arc::new(t.clone())),
                Some("Eyes_Gradient") => tint_config.eyes.as_ref().map(|t| Arc::new(t.clone())),
                _ => None,
            };

            for root_node in &model.nodes {
                if let Some(anchor_node) = find_node_by_name(&scene.nodes, &root_node.name) {
                    println!("    Attaching node {} to anchor {}", root_node.name, anchor_node.name);
                    // Recursive function to process children
                    fn process_children(
                        children: &[models::Node],
                        parent_transform: glam::Mat4,
                        faces: &mut Vec<TintedFace>,
                        shapes: &mut Vec<models::Shape>,
                        texture: &Option<Arc<texture::Texture>>,
                        tint: &Option<Arc<texture::TintGradient>>,
                        tint_config: &renderer::TintConfig,
                        is_face: bool,
                    ) {
                        for child in children {
                            let mut local_pos = crate::math::vec3_from_blockymodel(child.position);

                            // Alignment Heuristics for Face cosmetic only
                            // The Face cosmetic has a detached face that needs repositioning
                            if is_face && child.name == "Face" {
                                local_pos.y += 20.0; // Correct for detachment offset
                                local_pos.z += 1.0; // Position face just behind eyes (eyes at ~13.5, face base at 12)
                            }
                            // Specifically move the eyes back in the head by a little bit.
                            if child.name.contains("Eye-Background") {
                                local_pos.z -= 0.7;
                            }
                            if child.name.contains("Eye") && !child.name.contains("Background") {
                                // Push it forward a little to not clip with the background
                                local_pos.z += 0.00001;
                            }

                            let local_rot = crate::math::quat_from_blockymodel(child.orientation);
                            let local_transform =
                                glam::Mat4::from_rotation_translation(local_rot, local_pos);
                            let world_transform = parent_transform * local_transform;

                            if let Some(ref shape) = child.shape {
                                if shape.visible {
                                    // Use get_tint_for_node to check if this node should be tinted
                                    // (it returns None for parts that shouldn't be tinted, like eye backgrounds/sclera)
                                    let active_tint =
                                        if tint_config.get_tint_for_node(&child.name).is_some() {
                                            tint.clone()
                                        } else {
                                            None
                                        };

                                    let geometry =
                                        geometry::generate_geometry(shape, world_transform);

                                    for face in geometry {
                                        faces.push((
                                            face,
                                            world_transform,
                                            Some(shape.clone()),
                                            Some(child.name.clone()),
                                            texture.clone(),
                                            active_tint.clone(),
                                        ));
                                    }
                                    shapes.push(shape.clone());
                                }
                            }

                            process_children(
                                &child.children,
                                world_transform,
                                faces,
                                shapes,
                                texture,
                                tint,
                                tint_config,
                                is_face,
                            );
                        }
                    }

                    // Process children of the root snapping node
                    process_children(
                        &root_node.children,
                        anchor_node.transform,
                        faces,
                        shapes,
                        &texture,
                        &tint,
                        tint_config,
                        def.id.contains("Face"),
                    );
                }
            }
        } else {
            eprintln!("  Failed to load model: {:?}", model_path);
        }
    } else {
        println!("Cosmetic ID {} not found in registry", cosmetic_id);
    }
}

fn main() {
    let model_path = Path::new("assets/Common/Characters/Player.blockymodel");
    let anim_path = Path::new("assets/Common/Characters/Animations/Default/Idle.blockyanim");

    let cosmetic_registry = load_cosmetic_registry();
    let model =
        models::parse_blockymodel_from_file(model_path).expect("Failed to load blockymodel");
    let animation =
        models::parse_blockyanim_from_file(anim_path).expect("Failed to load animation");

    let pose = animation::sample_animation(&animation, 0.0);
    let scene = scene::SceneGraph::from_blockymodel_with_pose(&model, &pose, None)
        .expect("Failed to build scene");

    let skin_config = skin::SkinConfig::from_file(Path::new("skin.json")).ok();
    let tints = if let Some(ref config) = skin_config {
        skin::ResolvedTints::from_skin_config(config, Path::new("assets/Common/TintGradients"))
    } else {
        let default_skin = Path::new("assets/Common/TintGradients/Skin_Tones/10.png").to_path_buf();
        skin::ResolvedTints {
            base_path: Path::new("assets/Common/TintGradients").to_path_buf(),
            skin_tone: default_skin,
            eye_color: None,
            hair_color: None,
            underwear_color: None,
        }
    };

    let skin_tint =
        texture::TintGradient::from_file(&tints.skin_tone).expect("Failed to load skin tint");
    let mut tint_config = renderer::TintConfig::with_skin(skin_tint);
    if let Some(ref path) = tints.eye_color {
        tint_config.eyes = texture::TintGradient::from_file(path).ok();
    }
    if let Some(ref path) = tints.hair_color {
        tint_config.hair = texture::TintGradient::from_file(path).ok();
    }
    if let Some(ref path) = tints.underwear_color {
        tint_config = tint_config.with_underwear(texture::TintGradient::from_file(path).unwrap());
    }

    let mut faces: Vec<TintedFace> = Vec::new();
    let mut shapes: Vec<models::Shape> = Vec::new();

    let node_names = [
        "Pelvis", "Belly", "Chest", "R-Thigh", "L-Thigh", "R-Arm", "L-Arm", "Head", "Neck",
    ];
    for name in node_names {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
            if name == "R-Thigh" || name == "L-Thigh" || name == "R-Arm" || name == "L-Arm" {
                collect_all_shapes_from_node_tinted(node, &mut faces, &mut shapes);
            } else {
                add_single_shape_tinted(node, name, &mut faces, &mut shapes);
            }
        }
    }

    // Filter out Head front face when Face cosmetic is present to prevent z-fighting
    // Keep all other Head faces (sides, top, back) for proper head rendering
    if let Some(ref config) = skin_config {
        if config.skin.face.is_some() {
            faces.retain(|(face, _, _, node_name, _, _)| {
                if let Some(name) = node_name {
                    !(name == "Head" && face.texture_face == "front")
                } else {
                    true
                }
            });
        }
    }

    if let Some(ref config) = skin_config {
        if let Some(ref id) = config.skin.face {
            load_and_attach_cosmetic(
                id,
                &cosmetic_registry,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref fid) = config.skin.eyes {
            load_and_attach_cosmetic(
                fid.split('.').next().unwrap(),
                &cosmetic_registry,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref fid) = config.skin.eyebrows {
            load_and_attach_cosmetic(
                fid.split('.').next().unwrap(),
                &cosmetic_registry,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref fid) = config.skin.mouth {
            load_and_attach_cosmetic(
                fid.split('.').next().unwrap(),
                &cosmetic_registry,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref id) = config.skin.ears {
            load_and_attach_cosmetic(
                id,
                &cosmetic_registry,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
    }

    let texture = texture::Texture::from_file(Path::new(
        "assets/Common/Characters/Player_Textures/Player_Greyscale.png",
    ))
    .unwrap();
    let camera = camera::Camera::new(
        glam::Vec3::new(80.0, 50.0, 80.0),
        glam::Vec3::new(0.0, 50.0, 0.0),
        160.0,
    );
    let image =
        renderer::render_scene_tinted(&faces, &texture, &camera, 512, 512, &tint_config).unwrap();
    output::export_png(&image, Path::new("pelvis_legs_render.png")).unwrap();
}
