//! Scene graph construction and transformation handling

use glam::Mat4;
use crate::models::{BlockyModel, Node, Shape};
use crate::math::{build_transform_with_offset, multiply_transforms};
use crate::error::Result;

/// A scene node with its transformation matrix
#[derive(Debug, Clone)]
pub struct SceneNode {
    pub id: String,
    pub name: String,
    pub transform: Mat4,
    pub shape: Option<Shape>,
    pub children: Vec<SceneNode>,
}

/// Scene graph built from a blockymodel
#[derive(Debug)]
pub struct SceneGraph {
    pub nodes: Vec<SceneNode>,
}

impl SceneGraph {
    /// Build a scene graph from a parsed blockymodel
    pub fn from_blockymodel(model: &BlockyModel) -> Result<Self> {
        let mut nodes = Vec::new();
        
        for node in &model.nodes {
            let scene_node = build_scene_node(node, Mat4::IDENTITY)?;
            nodes.push(scene_node);
        }
        
        Ok(SceneGraph { nodes })
    }
    
    /// Get all visible nodes with shapes (flattened)
    pub fn get_visible_shapes(&self) -> Vec<(&SceneNode, Mat4)> {
        let mut result = Vec::new();
        for node in &self.nodes {
            collect_visible_shapes(node, Mat4::IDENTITY, &mut result);
        }
        result
    }
}

fn build_scene_node(node: &Node, parent_transform: Mat4) -> Result<SceneNode> {
    // Build transform for this node
    let node_transform = build_transform_with_offset(
        node.position,
        node.orientation,
        Vector3 { x: 1.0, y: 1.0, z: 1.0 }, // Base scale
        Vector3::zero(), // Offset applied later if shape exists
    );
    
    // Combine with parent transform
    let world_transform = multiply_transforms(parent_transform, node_transform);
    
    // Process shape if present
    let shape = if let Some(ref s) = node.shape {
        // Apply shape offset to transform
        if s.visible {
            Some(s.clone())
        } else {
            None // Filter out invisible shapes
        }
    } else {
        None
    };
    
    // Build final transform with shape offset and stretch if shape exists
    // NOTE: Shape transformations (offset/stretch) only affect this node's geometry,
    // not its children. Children should only inherit position/orientation transforms.
    let final_transform = if let Some(ref s) = &shape {
        // Apply shape offset
        let offset_transform = Mat4::from_translation(crate::math::vec3_from_blockymodel(s.offset));
        let transform_with_offset = multiply_transforms(world_transform, offset_transform);
        
        // Apply stretch
        let stretch = crate::math::vec3_from_blockymodel(s.stretch);
        let scale_transform = Mat4::from_scale(stretch);
        multiply_transforms(transform_with_offset, scale_transform)
    } else {
        world_transform
    };
    
    // Recursively build children
    // IMPORTANT: Pass world_transform (position/orientation only), not final_transform
    // (which includes shape offset/stretch). Shape transformations should not affect children.
    let mut children = Vec::new();
    for child in &node.children {
        let child_node = build_scene_node(child, world_transform)?;
        children.push(child_node);
    }
    
    Ok(SceneNode {
        id: node.id.clone(),
        name: node.name.clone(),
        transform: final_transform,
        shape,
        children,
    })
}

fn collect_visible_shapes<'a>(
    node: &'a SceneNode,
    _transform: Mat4, // Unused - node.transform already contains complete world transform
    result: &mut Vec<(&'a SceneNode, Mat4)>,
) {
    // node.transform already contains the complete world transform (including all ancestors)
    // built in build_scene_node, so we use it directly without multiplying.
    // The transform parameter is kept for API consistency but not used.
    
    if let Some(ref shape) = node.shape {
        if shape.visible {
            result.push((node, node.transform));
        }
    }
    
    for child in &node.children {
        // Pass node.transform (which is already the world transform) for consistency,
        // though it's not actually used since child.transform is also a world transform.
        collect_visible_shapes(child, node.transform, result);
    }
}

// Helper to convert Vector3 - we'll use the math module
use crate::models::Vector3;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::parse_blockymodel;

    #[test]
    fn test_build_scene_graph_single_node() {
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Root",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "children": []
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        assert_eq!(scene.nodes.len(), 1);
        assert_eq!(scene.nodes[0].name, "Root");
    }

    #[test]
    fn test_build_scene_graph_with_nested_children() {
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Parent",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "children": [
                        {
                            "id": "1",
                            "name": "Child",
                            "position": {"x": 1, "y": 2, "z": 3},
                            "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                            "children": [
                                {
                                    "id": "2",
                                    "name": "Grandchild",
                                    "position": {"x": 10, "y": 20, "z": 30},
                                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                                    "children": []
                                }
                            ]
                        }
                    ]
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        assert_eq!(scene.nodes.len(), 1);
        assert_eq!(scene.nodes[0].children.len(), 1);
        assert_eq!(scene.nodes[0].children[0].name, "Child");
        assert_eq!(scene.nodes[0].children[0].children.len(), 1);
        assert_eq!(scene.nodes[0].children[0].children[0].name, "Grandchild");
    }

    #[test]
    fn test_apply_parent_transforms_to_children() {
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Parent",
                    "position": {"x": 10, "y": 20, "z": 30},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "children": [
                        {
                            "id": "1",
                            "name": "Child",
                            "position": {"x": 1, "y": 2, "z": 3},
                            "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                            "children": []
                        }
                    ]
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        // Child's world position should be parent + child local position
        let child = &scene.nodes[0].children[0];
        let origin = Vector3::zero();
        let world_pos = crate::math::transform_point(child.transform, origin);
        
        // Should be at parent position + child position
        assert!((world_pos.x - 11.0).abs() < 0.1);
        assert!((world_pos.y - 22.0).abs() < 0.1);
        assert!((world_pos.z - 33.0).abs() < 0.1);
    }

    #[test]
    fn test_handle_invisible_nodes() {
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Visible",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "shape": {
                        "type": "box",
                        "offset": {"x": 0, "y": 0, "z": 0},
                        "stretch": {"x": 1, "y": 1, "z": 1},
                        "settings": {
                            "size": {"x": 32, "y": 32, "z": 32}
                        },
                        "textureLayout": {},
                        "visible": true,
                        "doubleSided": false,
                        "shadingMode": "flat"
                    },
                    "children": []
                },
                {
                    "id": "1",
                    "name": "Invisible",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "shape": {
                        "type": "box",
                        "offset": {"x": 0, "y": 0, "z": 0},
                        "stretch": {"x": 1, "y": 1, "z": 1},
                        "settings": {
                            "size": {"x": 32, "y": 32, "z": 32}
                        },
                        "textureLayout": {},
                        "visible": false,
                        "doubleSided": false,
                        "shadingMode": "flat"
                    },
                    "children": []
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        let visible_shapes = scene.get_visible_shapes();
        assert_eq!(visible_shapes.len(), 1);
        assert_eq!(visible_shapes[0].0.name, "Visible");
    }

    #[test]
    fn test_transform_chain() {
        // Test grandparent -> parent -> child transform chain
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Grandparent",
                    "position": {"x": 100, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "children": [
                        {
                            "id": "1",
                            "name": "Parent",
                            "position": {"x": 10, "y": 0, "z": 0},
                            "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                            "children": [
                                {
                                    "id": "2",
                                    "name": "Child",
                                    "position": {"x": 1, "y": 0, "z": 0},
                                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                                    "children": []
                                }
                            ]
                        }
                    ]
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        let child = &scene.nodes[0].children[0].children[0];
        let origin = Vector3::zero();
        let world_pos = crate::math::transform_point(child.transform, origin);
        
        // Should be at 100 + 10 + 1 = 111
        assert!((world_pos.x - 111.0).abs() < 0.1);
    }

    #[test]
    fn test_stretch_transformations() {
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Stretched",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "shape": {
                        "type": "box",
                        "offset": {"x": 0, "y": 0, "z": 0},
                        "stretch": {"x": 2, "y": 3, "z": 4},
                        "settings": {
                            "size": {"x": 10, "y": 10, "z": 10}
                        },
                        "textureLayout": {},
                        "visible": true,
                        "doubleSided": false,
                        "shadingMode": "flat"
                    },
                    "children": []
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        // Stretch should be stored in shape, transform should account for it
        let node = &scene.nodes[0];
        assert!(node.shape.is_some());
        let shape = node.shape.as_ref().unwrap();
        assert!((shape.stretch.x - 2.0).abs() < 0.001);
        assert!((shape.stretch.y - 3.0).abs() < 0.001);
        assert!((shape.stretch.z - 4.0).abs() < 0.001);
    }

    #[test]
    fn test_offset_transformations() {
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Offset",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "shape": {
                        "type": "box",
                        "offset": {"x": 5, "y": 10, "z": 15},
                        "stretch": {"x": 1, "y": 1, "z": 1},
                        "settings": {
                            "size": {"x": 10, "y": 10, "z": 10}
                        },
                        "textureLayout": {},
                        "visible": true,
                        "doubleSided": false,
                        "shadingMode": "flat"
                    },
                    "children": []
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        let node = &scene.nodes[0];
        let origin = Vector3::zero();
        let world_pos = crate::math::transform_point(node.transform, origin);
        
        // Offset should be applied to transform
        assert!((world_pos.x - 5.0).abs() < 0.1);
        assert!((world_pos.y - 10.0).abs() < 0.1);
        assert!((world_pos.z - 15.0).abs() < 0.1);
    }

    #[test]
    fn test_shape_transforms_dont_affect_children() {
        // Test that shape offset and stretch don't affect child node positions
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Parent",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "shape": {
                        "type": "box",
                        "offset": {"x": 10, "y": 20, "z": 30},
                        "stretch": {"x": 2, "y": 2, "z": 2},
                        "settings": {
                            "size": {"x": 10, "y": 10, "z": 10}
                        },
                        "textureLayout": {},
                        "visible": true,
                        "doubleSided": false,
                        "shadingMode": "flat"
                    },
                    "children": [
                        {
                            "id": "1",
                            "name": "Child",
                            "position": {"x": 5, "y": 5, "z": 5},
                            "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                            "children": []
                        }
                    ]
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        let child = &scene.nodes[0].children[0];
        let origin = Vector3::zero();
        let world_pos = crate::math::transform_point(child.transform, origin);
        
        // Child should be at its own position (5, 5, 5), NOT affected by parent's shape offset (10, 20, 30)
        // Shape offset should only affect the parent's geometry, not child positions
        assert!((world_pos.x - 5.0).abs() < 0.1, "Child X should be 5, not affected by parent shape offset");
        assert!((world_pos.y - 5.0).abs() < 0.1, "Child Y should be 5, not affected by parent shape offset");
        assert!((world_pos.z - 5.0).abs() < 0.1, "Child Z should be 5, not affected by parent shape offset");
        
        // Parent's transform should include shape offset (for its own geometry)
        let parent = &scene.nodes[0];
        let parent_origin = Vector3::zero();
        let parent_world_pos = crate::math::transform_point(parent.transform, parent_origin);
        
        // Parent's geometry should be offset by shape offset
        assert!((parent_world_pos.x - 10.0).abs() < 0.1, "Parent geometry should be offset by shape offset");
        assert!((parent_world_pos.y - 20.0).abs() < 0.1, "Parent geometry should be offset by shape offset");
        assert!((parent_world_pos.z - 30.0).abs() < 0.1, "Parent geometry should be offset by shape offset");
    }

    #[test]
    fn test_get_visible_shapes_no_double_transform() {
        // Test that get_visible_shapes doesn't apply transforms twice
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Parent",
                    "position": {"x": 10, "y": 20, "z": 30},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "shape": {
                        "type": "box",
                        "offset": {"x": 0, "y": 0, "z": 0},
                        "stretch": {"x": 1, "y": 1, "z": 1},
                        "settings": {
                            "size": {"x": 10, "y": 10, "z": 10}
                        },
                        "textureLayout": {},
                        "visible": true,
                        "doubleSided": false,
                        "shadingMode": "flat"
                    },
                    "children": [
                        {
                            "id": "1",
                            "name": "Child",
                            "position": {"x": 5, "y": 5, "z": 5},
                            "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                            "shape": {
                                "type": "box",
                                "offset": {"x": 0, "y": 0, "z": 0},
                                "stretch": {"x": 1, "y": 1, "z": 1},
                                "settings": {
                                    "size": {"x": 5, "y": 5, "z": 5}
                                },
                                "textureLayout": {},
                                "visible": true,
                                "doubleSided": false,
                                "shadingMode": "flat"
                            },
                            "children": []
                        }
                    ]
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        let visible_shapes = scene.get_visible_shapes();
        assert_eq!(visible_shapes.len(), 2);
        
        // Check parent transform
        let (parent_node, parent_transform) = visible_shapes.iter()
            .find(|(n, _)| n.name == "Parent")
            .unwrap();
        
        // Transform should match the node's stored transform (not double-applied)
        assert_eq!(*parent_transform, parent_node.transform);
        
        // Check child transform
        let (child_node, child_transform) = visible_shapes.iter()
            .find(|(n, _)| n.name == "Child")
            .unwrap();
        
        // Transform should match the node's stored transform (not double-applied)
        assert_eq!(*child_transform, child_node.transform);
        
        // Verify child position is correct (parent position + child position)
        let origin = Vector3::zero();
        let child_world_pos = crate::math::transform_point(*child_transform, origin);
        
        // Should be at (10+5, 20+5, 30+5) = (15, 25, 35)
        assert!((child_world_pos.x - 15.0).abs() < 0.1, "Child X should be 15 (10+5), not double-transformed");
        assert!((child_world_pos.y - 25.0).abs() < 0.1, "Child Y should be 25 (20+5), not double-transformed");
        assert!((child_world_pos.z - 35.0).abs() < 0.1, "Child Z should be 35 (30+5), not double-transformed");
    }

    #[test]
    fn test_get_visible_shapes() {
        let json = r#"
        {
            "nodes": [
                {
                    "id": "0",
                    "name": "Box1",
                    "position": {"x": 0, "y": 0, "z": 0},
                    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                    "shape": {
                        "type": "box",
                        "offset": {"x": 0, "y": 0, "z": 0},
                        "stretch": {"x": 1, "y": 1, "z": 1},
                        "settings": {
                            "size": {"x": 32, "y": 32, "z": 32}
                        },
                        "textureLayout": {},
                        "visible": true,
                        "doubleSided": false,
                        "shadingMode": "flat"
                    },
                    "children": [
                        {
                            "id": "1",
                            "name": "Box2",
                            "position": {"x": 0, "y": 0, "z": 0},
                            "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
                            "shape": {
                                "type": "box",
                                "offset": {"x": 0, "y": 0, "z": 0},
                                "stretch": {"x": 1, "y": 1, "z": 1},
                                "settings": {
                                    "size": {"x": 16, "y": 16, "z": 16}
                                },
                                "textureLayout": {},
                                "visible": true,
                                "doubleSided": false,
                                "shadingMode": "flat"
                            },
                            "children": []
                        }
                    ]
                }
            ]
        }
        "#;
        
        let model = parse_blockymodel(json).unwrap();
        let scene = SceneGraph::from_blockymodel(&model).unwrap();
        
        let visible_shapes = scene.get_visible_shapes();
        assert_eq!(visible_shapes.len(), 2);
        assert_eq!(visible_shapes[0].0.name, "Box1");
        assert_eq!(visible_shapes[1].0.name, "Box2");
    }
}
