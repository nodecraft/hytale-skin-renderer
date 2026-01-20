use hytale_skin_renderer::cosmetics::CosmeticDefinition;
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

struct FullCosmeticRegistry {
    faces: HashMap<String, CosmeticDefinition>,
    eyes: HashMap<String, CosmeticDefinition>,
    eyebrows: HashMap<String, CosmeticDefinition>,
    mouths: HashMap<String, CosmeticDefinition>,
    ears: HashMap<String, CosmeticDefinition>,
    haircuts: HashMap<String, CosmeticDefinition>,
    facial_hair: HashMap<String, CosmeticDefinition>,
    underwear: HashMap<String, CosmeticDefinition>,
    face_accessories: HashMap<String, CosmeticDefinition>,
}

fn load_full_registry() -> FullCosmeticRegistry {
    fn load_file(path: &str) -> HashMap<String, CosmeticDefinition> {
        let mut map = HashMap::new();
        if let Ok(file) = File::open(path) {
            let reader = BufReader::new(file);
            if let Ok(cosmetics) = serde_json::from_reader::<_, Vec<CosmeticDefinition>>(reader) {
                for cosmetic in cosmetics {
                    map.insert(cosmetic.id.clone(), cosmetic);
                }
            }
        }
        map
    }

    FullCosmeticRegistry {
        faces: load_file("assets/Cosmetics/CharacterCreator/Faces.json"),
        eyes: load_file("assets/Cosmetics/CharacterCreator/Eyes.json"),
        eyebrows: load_file("assets/Cosmetics/CharacterCreator/Eyebrows.json"),
        mouths: load_file("assets/Cosmetics/CharacterCreator/Mouths.json"),
        ears: load_file("assets/Cosmetics/CharacterCreator/Ears.json"),
        haircuts: load_file("assets/Cosmetics/CharacterCreator/Haircuts.json"),
        facial_hair: load_file("assets/Cosmetics/CharacterCreator/FacialHair.json"),
        underwear: load_file("assets/Cosmetics/CharacterCreator/Underwear.json"),
        face_accessories: load_file("assets/Cosmetics/CharacterCreator/FaceAccessory.json"),
    }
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

/// Check if a cosmetic ID is valid (not null, not empty)
fn is_valid_cosmetic_id(id: &str) -> bool {
    !id.is_empty() && id != "null"
}

fn load_and_attach_cosmetic(
    cosmetic_id: &str,
    registry: &HashMap<String, CosmeticDefinition>,
    scene: &scene::SceneGraph,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    tint_config: &renderer::TintConfig,
) {
    if let Some(def) = registry.get(cosmetic_id) {
        let model_path_str = match &def.model {
            Some(m) => m,
            None => {
                println!(
                    "  Cosmetic {} has no base model, skipping base attachment",
                    cosmetic_id
                );
                return;
            }
        };
        let texture_path_str = match &def.greyscale_texture {
            Some(t) => t,
            None => {
                println!(
                    "  Cosmetic {} has no base texture, skipping base attachment",
                    cosmetic_id
                );
                return;
            }
        };

        println!(
            "Loading cosmetic: {} (model: {})",
            cosmetic_id, model_path_str
        );
        let model_path = Path::new("assets/Common").join(model_path_str);

        if let Ok(model) = models::parse_blockymodel_from_file(&model_path) {
            println!("  Found model file, attaching to scene...");
            let texture_path = Path::new("assets/Common").join(texture_path_str);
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
                    println!(
                        "    Attaching node {} to anchor {}",
                        root_node.name, anchor_node.name
                    );

                    let anchor_offset = if let Some(ref s) = anchor_node.shape {
                        glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
                    } else {
                        glam::Vec3::ZERO
                    };
                    let initial_parent_transform =
                        anchor_node.transform * glam::Mat4::from_translation(anchor_offset);

                    // Recursive function to process children
                    // isPiece nodes should snap to the matching player bone's transform
                    fn process_children(
                        children: &[models::Node],
                        parent_transform: glam::Mat4,
                        faces: &mut Vec<TintedFace>,
                        shapes: &mut Vec<models::Shape>,
                        texture: &Option<Arc<texture::Texture>>,
                        tint: &Option<Arc<texture::TintGradient>>,
                        tint_config: &renderer::TintConfig,
                        is_face: bool,
                        scene: &scene::SceneGraph,
                    ) {
                        for child in children {
                            // Check if this node should snap to a player bone.
                            // This happens when:
                            // 1. The node has isPiece=true, OR
                            // 2. The node matches a player bone by name AND has no visible shape
                            //    (indicating it's a skeleton bone placeholder)
                            let is_piece = child
                                .shape
                                .as_ref()
                                .and_then(|s| s.settings.is_piece)
                                .unwrap_or(false);

                            let has_visible_shape = child
                                .shape
                                .as_ref()
                                .map(|s| s.visible && s.shape_type != models::ShapeType::None)
                                .unwrap_or(false);

                            // Find matching player bone
                            let player_bone = find_node_by_name(&scene.nodes, &child.name);

                            // Snap if: isPiece flag, OR (matches player bone AND no visible shape)
                            let should_snap =
                                is_piece || (player_bone.is_some() && !has_visible_shape);

                            let world_transform = if should_snap {
                                if let Some(anchor) = player_bone {
                                    // Use the player bone's full transform (including rotation!)
                                    // This is crucial for proper alignment with animated poses
                                    anchor.transform
                                } else {
                                    // Fallback if no matching bone found
                                    let local_pos =
                                        crate::math::vec3_from_blockymodel(child.position);
                                    let local_rot =
                                        crate::math::quat_from_blockymodel(child.orientation);
                                    let local_transform =
                                        glam::Mat4::from_rotation_translation(local_rot, local_pos);
                                    parent_transform * local_transform
                                }
                            } else {
                                let local_pos = crate::math::vec3_from_blockymodel(child.position);
                                let local_rot =
                                    crate::math::quat_from_blockymodel(child.orientation);
                                let local_transform =
                                    glam::Mat4::from_rotation_translation(local_rot, local_pos);
                                parent_transform * local_transform
                            };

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

                            // For children of snapping nodes, use the matching player bone's offset
                            let child_parent_transform = if should_snap {
                                if let Some(anchor) = player_bone {
                                    let anchor_offset = if let Some(ref s) = anchor.shape {
                                        glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
                                    } else {
                                        glam::Vec3::ZERO
                                    };
                                    world_transform * glam::Mat4::from_translation(anchor_offset)
                                } else {
                                    let child_offset = if let Some(ref s) = child.shape {
                                        glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
                                    } else {
                                        glam::Vec3::ZERO
                                    };
                                    world_transform * glam::Mat4::from_translation(child_offset)
                                }
                            } else {
                                let child_offset = if let Some(ref s) = child.shape {
                                    glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
                                } else {
                                    glam::Vec3::ZERO
                                };
                                world_transform * glam::Mat4::from_translation(child_offset)
                            };

                            process_children(
                                &child.children,
                                child_parent_transform,
                                faces,
                                shapes,
                                texture,
                                tint,
                                tint_config,
                                is_face,
                                scene,
                            );
                        }
                    }

                    // Process children of the root snapping node
                    process_children(
                        &root_node.children,
                        initial_parent_transform,
                        faces,
                        shapes,
                        &texture,
                        &tint,
                        tint_config,
                        def.id.contains("Face"),
                        scene,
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

fn attach_variant(
    def: &CosmeticDefinition,
    variant_id: &str,
    _registry: &HashMap<String, CosmeticDefinition>,
    scene: &scene::SceneGraph,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    tint_config: &renderer::TintConfig,
) {
    if let Some(variants) = &def.variants {
        if let Some(variant) = variants.get(variant_id) {
            println!("Applying variant: {} to cosmetic: {}", variant_id, def.id);
            let mut variant_def = def.clone();
            variant_def.model = Some(variant.model.clone());
            variant_def.greyscale_texture = Some(variant.greyscale_texture.clone());

            let vid = variant_def.id.clone();
            let mut temp_registry = HashMap::new();
            temp_registry.insert(vid.clone(), variant_def);

            load_and_attach_cosmetic(&vid, &temp_registry, scene, faces, shapes, tint_config);
        }
    }
}

fn main() {
    let model_path = Path::new("assets/Common/Characters/Player.blockymodel");
    let anim_path = Path::new("assets/Common/Characters/Animations/Default/Idle.blockyanim");

    let full_registry = load_full_registry();

    // Load hair fallbacks
    let fallbacks_path = Path::new("assets/Cosmetics/CharacterCreator/HaircutFallbacks.json");
    let fallbacks: HashMap<String, String> = if let Ok(file) = File::open(fallbacks_path) {
        let reader = BufReader::new(file);
        serde_json::from_reader(reader).unwrap_or_default()
    } else {
        HashMap::new()
    };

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
    tint_config.apply_resolved_tints(&tints);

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
                &full_registry.faces,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref fid) = config.skin.eyes {
            load_and_attach_cosmetic(
                fid.split('.').next().unwrap(),
                &full_registry.eyes,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref fid) = config.skin.eyebrows {
            load_and_attach_cosmetic(
                fid.split('.').next().unwrap(),
                &full_registry.eyebrows,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref id_full) = config.skin.mouth {
            load_and_attach_cosmetic(
                id_full.split('.').next().unwrap(),
                &full_registry.mouths,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }
        if let Some(ref id_full) = config.skin.facial_hair {
            let cosmetic_id = id_full.split('.').next().unwrap();
            if is_valid_cosmetic_id(cosmetic_id) {
                println!("Attaching facial hair: {}", cosmetic_id);
                load_and_attach_cosmetic(
                    cosmetic_id,
                    &full_registry.facial_hair,
                    &scene,
                    &mut faces,
                    &mut shapes,
                    &tint_config,
                );
            }
        }
        if let Some(ref id) = config.skin.ears {
            load_and_attach_cosmetic(
                id,
                &full_registry.ears,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }

        // Handle haircut
        if let Some(ref haircut_str) = config.skin.haircut {
            let mut parts = haircut_str.split('.');
            let haircut_id = parts.next().unwrap();
            let variant_or_color = parts.next();

            if let Some(def) = full_registry.haircuts.get(haircut_id) {
                // 1. Check for generic fallback
                if def.requires_generic_haircut.unwrap_or(false) {
                    if let Some(hair_type) = &def.hair_type {
                        if let Some(fallback_id) = fallbacks.get(hair_type) {
                            println!("Attaching generic hair fallback: {}", fallback_id);
                            load_and_attach_cosmetic(
                                fallback_id,
                                &full_registry.haircuts,
                                &scene,
                                &mut faces,
                                &mut shapes,
                                &tint_config,
                            );
                        }
                    }
                }

                // 2. Attach main haircut or variant
                let mut attached = false;
                if let Some(v_id) = variant_or_color {
                    if let Some(variants) = &def.variants {
                        if variants.contains_key(v_id) {
                            attach_variant(
                                def,
                                v_id,
                                &full_registry.haircuts,
                                &scene,
                                &mut faces,
                                &mut shapes,
                                &tint_config,
                            );
                            attached = true;
                        }
                    }
                }

                if !attached {
                    load_and_attach_cosmetic(
                        haircut_id,
                        &full_registry.haircuts,
                        &scene,
                        &mut faces,
                        &mut shapes,
                        &tint_config,
                    );
                }
            }
        }

        // Clothing
        // Most clothing does Type.Tint
        // So Bra.Blue means a Blue tint gradient is used on the Bra cosmetic for the underwear slot.
        // Underwear
        if let Some(ref id) = config.skin.underwear {
            let type_id = id.split('.').next().unwrap();
            load_and_attach_cosmetic(
                type_id,
                &full_registry.underwear,
                &scene,
                &mut faces,
                &mut shapes,
                &tint_config,
            );
        }

        // Face accessory (glasses, eye patches, mouth covers, etc.)
        if let Some(ref id_full) = config.skin.face_accessory {
            let parts: Vec<&str> = id_full.split('.').collect();
            let cosmetic_id = parts[0];
            let color_variant = parts.get(1).copied();

            if is_valid_cosmetic_id(cosmetic_id) {
                println!(
                    "Attaching face accessory: {} (color: {:?})",
                    cosmetic_id, color_variant
                );

                if let Some(def) = full_registry.face_accessories.get(cosmetic_id) {
                    if let Some(model_path_str) = &def.model {
                        let model_path = Path::new("assets/Common").join(model_path_str);
                        if let Ok(model) = models::parse_blockymodel_from_file(&model_path) {
                            println!("  Loaded face accessory model: {:?}", model_path);

                            // Determine texture: use direct textures map if available, else greyscale
                            let (texture, tint) = if let Some(ref textures_map) = def.textures {
                                // Direct texture mode (e.g., EyePatch)
                                let color_key = color_variant.unwrap_or("Black");
                                if let Some(variant) = textures_map.get(color_key) {
                                    let tex_path =
                                        Path::new("assets/Common").join(&variant.texture);
                                    let tex =
                                        texture::Texture::from_file(&tex_path).ok().map(Arc::new);
                                    (tex, None) // No tinting for direct textures
                                } else {
                                    // Fallback to first available texture
                                    if let Some((_, first_variant)) = textures_map.iter().next() {
                                        let tex_path =
                                            Path::new("assets/Common").join(&first_variant.texture);
                                        let tex = texture::Texture::from_file(&tex_path)
                                            .ok()
                                            .map(Arc::new);
                                        (tex, None)
                                    } else {
                                        (None, None)
                                    }
                                }
                            } else if let Some(ref gs_tex) = def.greyscale_texture {
                                // Greyscale + gradient mode (e.g., Glasses)
                                let tex_path = Path::new("assets/Common").join(gs_tex);
                                let tex = texture::Texture::from_file(&tex_path).ok().map(Arc::new);

                                // Resolve tint from gradient set
                                let tint = match def.gradient_set.as_deref() {
                                    Some("Colored_Cotton") | Some("Faded_Leather") => {
                                        // Load color-specific gradient
                                        let color = color_variant.unwrap_or("Black");
                                        let gradient_path =
                                            Path::new("assets/Common/TintGradients")
                                                .join(def.gradient_set.as_ref().unwrap())
                                                .join(format!("{}.png", color));
                                        texture::TintGradient::from_file(&gradient_path)
                                            .ok()
                                            .map(Arc::new)
                                    }
                                    _ => None,
                                };

                                (tex, tint)
                            } else {
                                println!(
                                    "  Face accessory {} has no texture, skipping",
                                    cosmetic_id
                                );
                                (None, None)
                            };

                            // Attach to scene - reuse logic from load_and_attach_cosmetic
                            for root_node in &model.nodes {
                                if let Some(anchor_node) =
                                    find_node_by_name(&scene.nodes, &root_node.name)
                                {
                                    println!(
                                        "    Attaching face accessory to {}",
                                        anchor_node.name
                                    );

                                    let anchor_offset = if let Some(ref s) = anchor_node.shape {
                                        glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
                                    } else {
                                        glam::Vec3::ZERO
                                    };
                                    let initial_parent_transform = anchor_node.transform
                                        * glam::Mat4::from_translation(anchor_offset);

                                    // Process children using inline version of process_children logic
                                    fn process_face_accessory_children(
                                        children: &[models::Node],
                                        parent_transform: glam::Mat4,
                                        faces: &mut Vec<TintedFace>,
                                        shapes: &mut Vec<models::Shape>,
                                        texture: &Option<Arc<texture::Texture>>,
                                        tint: &Option<Arc<texture::TintGradient>>,
                                        scene: &scene::SceneGraph,
                                    ) {
                                        for child in children {
                                            let is_piece = child
                                                .shape
                                                .as_ref()
                                                .and_then(|s| s.settings.is_piece)
                                                .unwrap_or(false);

                                            let has_visible_shape = child
                                                .shape
                                                .as_ref()
                                                .map(|s| {
                                                    s.visible
                                                        && s.shape_type != models::ShapeType::None
                                                })
                                                .unwrap_or(false);

                                            let player_bone =
                                                find_node_by_name(&scene.nodes, &child.name);
                                            let should_snap = is_piece
                                                || (player_bone.is_some() && !has_visible_shape);

                                            let world_transform = if should_snap {
                                                if let Some(anchor) = player_bone {
                                                    anchor.transform
                                                } else {
                                                    let local_pos =
                                                        crate::math::vec3_from_blockymodel(
                                                            child.position,
                                                        );
                                                    let local_rot =
                                                        crate::math::quat_from_blockymodel(
                                                            child.orientation,
                                                        );
                                                    let local_transform =
                                                        glam::Mat4::from_rotation_translation(
                                                            local_rot, local_pos,
                                                        );
                                                    parent_transform * local_transform
                                                }
                                            } else {
                                                let local_pos = crate::math::vec3_from_blockymodel(
                                                    child.position,
                                                );
                                                let local_rot = crate::math::quat_from_blockymodel(
                                                    child.orientation,
                                                );
                                                let local_transform =
                                                    glam::Mat4::from_rotation_translation(
                                                        local_rot, local_pos,
                                                    );
                                                parent_transform * local_transform
                                            };

                                            if let Some(ref shape) = child.shape {
                                                if shape.visible {
                                                    let geometry = geometry::generate_geometry(
                                                        shape,
                                                        world_transform,
                                                    );
                                                    for face in geometry {
                                                        faces.push((
                                                            face,
                                                            world_transform,
                                                            Some(shape.clone()),
                                                            Some(child.name.clone()),
                                                            texture.clone(),
                                                            tint.clone(),
                                                        ));
                                                    }
                                                    shapes.push(shape.clone());
                                                }
                                            }

                                            let child_parent_transform = if should_snap {
                                                if let Some(anchor) = player_bone {
                                                    let anchor_offset =
                                                        if let Some(ref s) = anchor.shape {
                                                            glam::Vec3::new(
                                                                s.offset.x, s.offset.y, s.offset.z,
                                                            )
                                                        } else {
                                                            glam::Vec3::ZERO
                                                        };
                                                    world_transform
                                                        * glam::Mat4::from_translation(
                                                            anchor_offset,
                                                        )
                                                } else {
                                                    let child_offset =
                                                        if let Some(ref s) = child.shape {
                                                            glam::Vec3::new(
                                                                s.offset.x, s.offset.y, s.offset.z,
                                                            )
                                                        } else {
                                                            glam::Vec3::ZERO
                                                        };
                                                    world_transform
                                                        * glam::Mat4::from_translation(child_offset)
                                                }
                                            } else {
                                                let child_offset = if let Some(ref s) = child.shape
                                                {
                                                    glam::Vec3::new(
                                                        s.offset.x, s.offset.y, s.offset.z,
                                                    )
                                                } else {
                                                    glam::Vec3::ZERO
                                                };
                                                world_transform
                                                    * glam::Mat4::from_translation(child_offset)
                                            };

                                            process_face_accessory_children(
                                                &child.children,
                                                child_parent_transform,
                                                faces,
                                                shapes,
                                                texture,
                                                tint,
                                                scene,
                                            );
                                        }
                                    }

                                    process_face_accessory_children(
                                        &root_node.children,
                                        initial_parent_transform,
                                        &mut faces,
                                        &mut shapes,
                                        &texture,
                                        &tint,
                                        &scene,
                                    );
                                }
                            }
                        } else {
                            eprintln!("  Failed to load face accessory model: {:?}", model_path);
                        }
                    } // closes if let Some(model_path_str)
                } else {
                    println!("Face accessory {} not found in registry", cosmetic_id);
                }
            }
        }
    }

    let texture = texture::Texture::from_file(Path::new(
        "assets/Common/Characters/Player_Textures/Player_Greyscale.png",
    ))
    .unwrap();
    let camera = camera::Camera::new(
        glam::Vec3::new(80.0, 50.0, 80.0),
        glam::Vec3::new(0.0, 60.0, 0.0),
        140.0,
    );
    let image =
        renderer::render_scene_tinted(&faces, &texture, &camera, 1024, 1024, &tint_config).unwrap();
    output::export_png(&image, Path::new("pelvis_legs_render.png")).unwrap();
}
