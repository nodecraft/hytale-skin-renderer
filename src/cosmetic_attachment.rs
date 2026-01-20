use crate::{cosmetics, geometry, models, renderer, scene, texture};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Extended face tuple that includes node name for tint mapping and specific texture/tint
pub type TintedFace = (
    geometry::Face,
    glam::Mat4,
    Option<models::Shape>,
    Option<String>,
    Option<Arc<texture::Texture>>,
    Option<Arc<texture::TintGradient>>,
);

pub fn find_node_by_name<'a>(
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

pub fn collect_all_shapes_from_node_tinted(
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

pub fn add_single_shape_tinted(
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

pub fn load_and_attach_cosmetic(
    cosmetic_id: &str,
    registry: &HashMap<String, cosmetics::CosmeticDefinition>,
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
                // If there's no greyscale texture, but there are direct textures (e.g. face accessory), we might handle it differently.
                // But this function generally assumes standard cosmetics.
                // For face accessories that are special, we might need to look at how render_body handled it.
                // render_body had special handling for face_accessory using 'textures' map.
                // This function mimics the standard load_and_attach_cosmetic.

                // If it's a face accessory with direct textures, render_body handled it inline in main.
                // We should probably generalize this function to handle that or have a separate one.
                // For now, let's assume this handles standard cases and we'll see if we need to extend it.
                // Actually, looking at render_body, FaceAccessory logic was INLINED in main, not calling `load_and_attach_cosmetic`.
                // I should port that logic too so we can reuse code.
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

                    process_children(
                        &root_node.children,
                        initial_parent_transform,
                        faces,
                        shapes,
                        &texture,
                        &tint,
                        tint_config,
                        true,                    // check_tint_config
                        def.id.contains("Face"), // is_face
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

pub fn attach_variant(
    def: &cosmetics::CosmeticDefinition,
    variant_id: &str,
    _registry: &HashMap<String, cosmetics::CosmeticDefinition>,
    scene: &scene::SceneGraph,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    tint_config: &renderer::TintConfig,
) {
    if let Some(variants) = &def.variants {
        if let Some(variant) = variants.get(variant_id) {
            println!("Applying variant: {} to cosmetic: {}", variant_id, def.id);
            let mut variant_def = def.clone();
            variant_def.model = variant.model.clone();
            variant_def.greyscale_texture = variant.greyscale_texture.clone();

            let vid = variant_def.id.clone();
            let mut temp_registry = HashMap::new();
            temp_registry.insert(vid.clone(), variant_def);

            load_and_attach_cosmetic(&vid, &temp_registry, scene, faces, shapes, tint_config);
        }
    }
}

fn process_children(
    children: &[models::Node],
    parent_transform: glam::Mat4,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    texture: &Option<Arc<texture::Texture>>,
    tint: &Option<Arc<texture::TintGradient>>,
    tint_config: &renderer::TintConfig,
    check_tint_config: bool,
    is_face: bool,
    scene: &scene::SceneGraph,
) {
    for child in children {
        // Check if this node should snap to a player bone.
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
        let should_snap = is_piece || (player_bone.is_some() && !has_visible_shape);

        let world_transform = if should_snap {
            if let Some(anchor) = player_bone {
                // Use the player bone's full transform (including rotation!)
                anchor.transform
            } else {
                // Fallback if no matching bone found
                let local_pos = crate::math::vec3_from_blockymodel(child.position);
                let local_rot = crate::math::quat_from_blockymodel(child.orientation);
                let local_transform = glam::Mat4::from_rotation_translation(local_rot, local_pos);
                parent_transform * local_transform
            }
        } else {
            let local_pos = crate::math::vec3_from_blockymodel(child.position);
            let local_rot = crate::math::quat_from_blockymodel(child.orientation);
            let local_transform = glam::Mat4::from_rotation_translation(local_rot, local_pos);
            parent_transform * local_transform
        };

        if let Some(ref shape) = child.shape {
            if shape.visible {
                // Use get_tint_for_node to check if this node should be tinted
                // (it returns None for parts that shouldn't be tinted, like eye backgrounds/sclera)
                let active_tint = if check_tint_config {
                    if tint_config.get_tint_for_node(&child.name).is_some() {
                        tint.clone()
                    } else {
                        None
                    }
                } else {
                    tint.clone()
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
            check_tint_config,
            is_face,
            scene,
        );
    }
}

pub fn attach_face_accessory(
    id_full: &str,
    registry: &HashMap<String, cosmetics::CosmeticDefinition>,
    scene: &scene::SceneGraph,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    tint_config: &renderer::TintConfig,
) {
    let parts: Vec<&str> = id_full.split('.').collect();
    let cosmetic_id = parts[0];
    let color_variant = parts.get(1).copied();

    if cosmetics::is_valid_cosmetic_id(cosmetic_id) {
        println!(
            "Attaching face accessory: {} (color: {:?})",
            cosmetic_id, color_variant
        );

        if let Some(def) = registry.get(cosmetic_id) {
            if let Some(model_path_str) = &def.model {
                let model_path = Path::new("assets/Common").join(model_path_str);
                if let Ok(model) = models::parse_blockymodel_from_file(&model_path) {
                    println!("  Loaded face accessory model: {:?}", model_path);

                    // Determine texture: use direct textures map if available, else greyscale
                    let (texture, tint) = if let Some(ref textures_map) = def.textures {
                        // Direct texture mode (e.g., EyePatch)
                        let color_key = color_variant.unwrap_or("Black");
                        if let Some(variant) = textures_map.get(color_key) {
                            let tex_path = Path::new("assets/Common").join(&variant.texture);
                            let tex = texture::Texture::from_file(&tex_path).ok().map(Arc::new);
                            (tex, None) // No tinting for direct textures
                        } else {
                            // Fallback to first available texture
                            if let Some((_, first_variant)) = textures_map.iter().next() {
                                let tex_path =
                                    Path::new("assets/Common").join(&first_variant.texture);
                                let tex = texture::Texture::from_file(&tex_path).ok().map(Arc::new);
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
                                let gradient_path = Path::new("assets/Common/TintGradients")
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
                        println!("  Face accessory {} has no texture, skipping", cosmetic_id);
                        (None, None)
                    };

                    // Attach to scene - reuse logic from load_and_attach_cosmetic
                    for root_node in &model.nodes {
                        if let Some(anchor_node) = find_node_by_name(&scene.nodes, &root_node.name)
                        {
                            println!("    Attaching face accessory to {}", anchor_node.name);

                            let anchor_offset = if let Some(ref s) = anchor_node.shape {
                                glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
                            } else {
                                glam::Vec3::ZERO
                            };
                            let initial_parent_transform =
                                anchor_node.transform * glam::Mat4::from_translation(anchor_offset);

                            process_children(
                                &root_node.children,
                                initial_parent_transform,
                                faces,
                                shapes,
                                &texture,
                                &tint,
                                tint_config,
                                false, // check_tint_config (false for face accessories, as they use direct tint)
                                false, // is_face
                                scene,
                            );
                        }
                    }
                } else {
                    eprintln!("  Failed to load face accessory model: {:?}", model_path);
                }
            }
        }
    }
}

pub fn attach_cape(
    id_full: &str,
    registry: &HashMap<String, cosmetics::CosmeticDefinition>,
    scene: &scene::SceneGraph,
    faces: &mut Vec<TintedFace>,
    shapes: &mut Vec<models::Shape>,
    tint_config: &renderer::TintConfig,
) {
    let parts: Vec<&str> = id_full.split('.').collect();
    let cosmetic_id = parts[0];
    let _color = parts.get(1); // Not really used for attachment logic, but used for tint resolution upstream
    let variant_id = parts.get(2).copied();

    if cosmetics::is_valid_cosmetic_id(cosmetic_id) {
        if let Some(def) = registry.get(cosmetic_id) {
            // Determine which model/texture to use (base or variant)
            let (model_path_str, texture_path_str) = if let Some(v_id) = variant_id {
                if let Some(variants) = &def.variants {
                    if let Some(variant) = variants.get(v_id) {
                        (variant.model.clone(), variant.greyscale_texture.clone())
                    } else {
                        (def.model.clone(), def.greyscale_texture.clone())
                    }
                } else {
                    (def.model.clone(), def.greyscale_texture.clone())
                }
            } else {
                (def.model.clone(), def.greyscale_texture.clone())
            };

            if let Some(m_path) = model_path_str {
                let model_path = Path::new("assets/Common").join(m_path);
                if let Ok(model) = models::parse_blockymodel_from_file(&model_path) {
                    let texture = if let Some(t_path) = texture_path_str {
                        let tex_path = Path::new("assets/Common").join(t_path);
                        texture::Texture::from_file(&tex_path).ok().map(Arc::new)
                    } else {
                        None
                    };

                    // Determine tint
                    let tint = match def.gradient_set.as_deref() {
                        Some("Hair") => tint_config.hair.as_ref().map(|t| Arc::new(t.clone())),
                        _ => tint_config.cape.as_ref().map(|t| Arc::new(t.clone())),
                    };

                    // Attach to scene
                    for root_node in &model.nodes {
                        // Capes usually attach to "Body" (UpperBody? Chest?) or have their own logic.
                        // Standard cosmetics attach by matching root node name to scene node name.
                        if let Some(anchor_node) = find_node_by_name(&scene.nodes, &root_node.name)
                        {
                            let anchor_offset = if let Some(ref s) = anchor_node.shape {
                                glam::Vec3::new(s.offset.x, s.offset.y, s.offset.z)
                            } else {
                                glam::Vec3::ZERO
                            };
                            let initial_parent_transform =
                                anchor_node.transform * glam::Mat4::from_translation(anchor_offset);

                            process_children(
                                &root_node.children,
                                initial_parent_transform,
                                faces,
                                shapes,
                                &texture,
                                &tint,
                                tint_config,
                                false, // check_tint_config = false for capes to avoid skin tinting
                                false, // is_face
                                scene,
                            );
                        } else {
                            eprintln!(
                                "    Warning: Anchor node {} not found for cape",
                                root_node.name
                            );
                        }
                    }
                } else {
                    eprintln!("  Failed to load cape model: {:?}", model_path);
                }
            }
        }
    }
}
