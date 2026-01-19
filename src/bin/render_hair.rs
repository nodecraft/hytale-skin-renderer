use glam::Mat4;
use hytale_skin_renderer::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

type TintedFace = (
    geometry::Face,
    glam::Mat4,
    Option<models::Shape>,
    Option<String>,
    Option<Arc<texture::Texture>>,
    Option<Arc<texture::TintGradient>>,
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

fn attach_cosmetic(
    def: &cosmetics::CosmeticDefinition,
    scene: &scene::SceneGraph,
    faces: &mut Vec<TintedFace>,
    tint_config: &renderer::TintConfig,
    assets_path: &Path,
) {
    let model_path_str = match &def.model {
        Some(m) => m,
        None => {
            println!("  Cosmetic {} has no model, skipping", def.id);
            return;
        }
    };
    let texture_path_str = match &def.greyscale_texture {
        Some(t) => t,
        None => {
            println!("  Cosmetic {} has no texture, skipping", def.id);
            return;
        }
    };

    println!("Attaching cosmetic: {}", def.id);
    let model_path = assets_path.join(model_path_str);
    let texture_path = assets_path.join(texture_path_str);

    let model = match models::parse_blockymodel_from_file(&model_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("  Failed to load model {}: {}", model_path.display(), e);
            return;
        }
    };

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
            let anchor_offset = if let Some(ref s) = anchor_node.shape {
                glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
            } else {
                glam::Vec3::ZERO
            };
            let initial_transform =
                anchor_node.transform * glam::Mat4::from_translation(anchor_offset);

            process_children(
                &root_node.children,
                initial_transform,
                faces,
                &texture,
                &tint,
                tint_config,
            );
        }
    }
}

fn process_children(
    children: &[models::Node],
    parent_transform: Mat4,
    faces: &mut Vec<TintedFace>,
    texture: &Option<Arc<texture::Texture>>,
    tint: &Option<Arc<texture::TintGradient>>,
    tint_config: &renderer::TintConfig,
) {
    for child in children {
        let local_pos = crate::math::vec3_from_blockymodel(child.position);
        let local_rot = crate::math::quat_from_blockymodel(child.orientation);
        let local_transform = Mat4::from_rotation_translation(local_rot, local_pos);
        let world_transform = parent_transform * local_transform;

        if let Some(ref shape) = child.shape {
            if shape.visible {
                let active_tint = if tint_config.get_tint_for_node(&child.name).is_some() {
                    tint.clone()
                } else {
                    None
                };

                let geometry = geometry::generate_geometry(shape, world_transform);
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
            }
        }

        let child_offset = if let Some(ref s) = child.shape {
            glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
        } else {
            glam::Vec3::ZERO
        };
        let child_parent_transform = world_transform * Mat4::from_translation(child_offset);

        process_children(
            &child.children,
            child_parent_transform,
            faces,
            texture,
            tint,
            tint_config,
        );
    }
}

fn main() {
    let assets_path = Path::new("assets/Common");
    let registry = cosmetics::CosmeticRegistry::load_from_assets(Path::new("assets")).unwrap();

    // Load fallbacks
    let fallbacks_path = Path::new("assets/Cosmetics/CharacterCreator/HaircutFallbacks.json");
    let fallbacks: HashMap<String, String> = if let Ok(file) = File::open(fallbacks_path) {
        let reader = BufReader::new(file);
        serde_json::from_reader(reader).unwrap_or_default()
    } else {
        HashMap::new()
    };

    let model_path = assets_path.join("Characters/Player.blockymodel");
    let model = models::parse_blockymodel_from_file(&model_path).unwrap();
    let scene = scene::SceneGraph::from_blockymodel(&model).unwrap();

    let skin_config = skin::SkinConfig::from_file(Path::new("skin.json")).unwrap();
    let tints =
        skin::ResolvedTints::from_skin_config(&skin_config, &assets_path.join("TintGradients"));

    let skin_tint = texture::TintGradient::from_file(&tints.skin_tone).unwrap();
    let mut tint_config = renderer::TintConfig::with_skin(skin_tint);
    if let Some(ref path) = tints.eye_color {
        tint_config.eyes = texture::TintGradient::from_file(path).ok();
    }
    if let Some(ref path) = tints.hair_color {
        tint_config.hair = texture::TintGradient::from_file(path).ok();
    }

    let mut faces: Vec<TintedFace> = Vec::new();

    // Add player body parts
    let body_nodes = ["Head", "Torso", "Neck", "Pelvis", "Chest", "Belly"];
    for name in body_nodes {
        if let Some(node) = find_node_by_name(&scene.nodes, name) {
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
                }
            }
        }
    }

    // Add hair
    if let Some(ref haircut_str) = skin_config.skin.haircut {
        let mut parts = haircut_str.split('.');
        let haircut_id = parts.next().unwrap();
        let variant_id = parts.next(); // Some strings might have Variant.Color

        if let Some(def) = registry.get_haircut(haircut_id) {
            // Check if we need generic fallback
            if def.requires_generic_haircut.unwrap_or(false) {
                if let Some(hair_type) = &def.hair_type {
                    if let Some(fallback_id) = fallbacks.get(hair_type) {
                        if let Some(fallback_def) = registry.get_haircut(fallback_id) {
                            println!("Adding generic fallback: {}", fallback_id);
                            attach_cosmetic(
                                fallback_def,
                                &scene,
                                &mut faces,
                                &tint_config,
                                assets_path,
                            );
                        }
                    }
                }
            }

            // Handle variants
            if let Some(v_id) = variant_id {
                if let Some(variants) = &def.variants {
                    if let Some(variant) = variants.get(v_id) {
                        println!("Using variant: {}", v_id);
                        let mut variant_def = def.clone();
                        variant_def.model = Some(variant.model.clone());
                        variant_def.greyscale_texture = Some(variant.greyscale_texture.clone());
                        attach_cosmetic(
                            &variant_def,
                            &scene,
                            &mut faces,
                            &tint_config,
                            assets_path,
                        );
                    } else {
                        // If variant not found, maybe the second part was just the color?
                        // "WavyShort.BrownDark" -> WavyShort is ID, BrownDark is color.
                        // "Slickback.SlickbackCowlick.BrownDark" -> Slickback is ID, SlickbackCowlick is variant, BrownDark is color.
                        attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
                    }
                } else {
                    attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
                }
            } else {
                attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
            }
        }
    }

    // Add face features
    if let Some(ref id) = skin_config.skin.face {
        if let Some(def) = registry.get_face_feature(id) {
            attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
        }
    }
    if let Some(ref id_full) = skin_config.skin.eyes {
        let id = id_full.split('.').next().unwrap();
        if let Some(def) = registry.get_face_feature(id) {
            attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
        }
    }
    if let Some(ref id_full) = skin_config.skin.eyebrows {
        let id = id_full.split('.').next().unwrap();
        if let Some(def) = registry.get_face_feature(id) {
            attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
        }
    }
    if let Some(ref id_full) = skin_config.skin.mouth {
        let id = id_full.split('.').next().unwrap();
        if let Some(def) = registry.get_face_feature(id) {
            attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
        }
    }
    if let Some(ref id) = skin_config.skin.ears {
        if let Some(def) = registry.get_face_feature(id) {
            attach_cosmetic(def, &scene, &mut faces, &tint_config, assets_path);
        }
    }

    // Filter out Head front face when Face cosmetic is present to prevent z-fighting
    if skin_config.skin.face.is_some() {
        faces.retain(|(face, _, _, node_name, _, _)| {
            if let Some(name) = node_name {
                !(name == "Head" && face.texture_face == "front")
            } else {
                true
            }
        });
    }

    let player_texture = texture::Texture::from_file(
        &assets_path.join("Characters/Player_Textures/Player_Greyscale.png"),
    )
    .unwrap();
    let camera = camera::Camera::new(
        glam::Vec3::new(40.0, 100.0, 40.0),
        glam::Vec3::new(0.0, 95.0, 0.0),
        80.0,
    );

    let image =
        renderer::render_scene_tinted(&faces, &player_texture, &camera, 512, 512, &tint_config)
            .unwrap();
    output::export_png(&image, Path::new("hair_render.png")).unwrap();
    println!("Rendered to hair_render.png");
}
