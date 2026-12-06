//! glTF 2.0 (`.glb`) export of a building.
//!
//! The node tree mirrors the element tree. Elements with a collider get an extra child named
//! `<name>-colonly`, which Godot's importer turns into a `StaticBody3D`.

use std::collections::BTreeMap;

use glam::DMat4;
use gltf_json as json;
use json::accessor::{ComponentType, Type};
use json::validation::{Checked, USize64};
use procedura_arch::{ElementMesh, Material, MeshBuilder};
use procedura_core::{Element, ElementId, ElementTree, Value};

/// Export failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The glTF document could not be serialized.
    #[error("cannot serialize glTF")]
    Serialize(#[source] json::Error),
    /// The binary buffer is too large for a GLB container.
    #[error("GLB payload exceeds 4 GiB")]
    TooLarge,
}

/// Engine-specific export profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Profile {
    /// Godot 4, first-person: collision nodes with the `-colonly` suffix.
    #[default]
    GodotFpp,
}

/// Serializes the building as a binary glTF.
///
/// # Errors
///
/// Returns [`Error::Serialize`] if JSON encoding fails and [`Error::TooLarge`] for payloads over 4 GiB.
pub fn export_glb(tree: &ElementTree, meshes: &[ElementMesh], profile: Profile) -> Result<Vec<u8>, Error> {
    let Profile::GodotFpp = profile;
    let mut writer = Writer::default();
    for mesh in meshes {
        writer.add_mesh(&mesh.id, &mesh.name, mesh.material, &mesh.mesh, false);
        if let Some(collision) = &mesh.collision {
            writer.add_mesh(&mesh.id, &mesh.name, mesh.material, collision, true);
        }
    }
    writer.build_nodes(tree, meshes);
    writer.finish()
}

#[derive(Default)]
struct Writer {
    buffer: Vec<u8>,
    views: Vec<json::buffer::View>,
    accessors: Vec<json::Accessor>,
    meshes: Vec<json::Mesh>,
    materials: Vec<json::Material>,
    material_index: BTreeMap<Material, u32>,
    mesh_index: BTreeMap<ElementId, u32>,
    collision_index: BTreeMap<ElementId, u32>,
    nodes: Vec<json::Node>,
    roots: Vec<u32>,
}

fn index_u32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

impl Writer {
    fn push_view(&mut self, bytes: &[u8], target: json::buffer::Target) -> u32 {
        while !self.buffer.len().is_multiple_of(4) {
            self.buffer.push(0);
        }
        let view = json::buffer::View {
            buffer: json::Index::new(0),
            byte_length: USize64::from(bytes.len()),
            byte_offset: Some(USize64::from(self.buffer.len())),
            byte_stride: None,
            extensions: None,
            extras: None,
            name: None,
            target: Some(Checked::Valid(target)),
        };
        self.buffer.extend_from_slice(bytes);
        self.views.push(view);
        index_u32(self.views.len() - 1)
    }

    fn push_accessor(
        &mut self,
        view: u32,
        count: usize,
        component: ComponentType,
        kind: Type,
        min: Option<Vec<f32>>,
        max: Option<Vec<f32>>,
    ) -> u32 {
        self.accessors.push(json::Accessor {
            buffer_view: Some(json::Index::new(view)),
            byte_offset: Some(USize64(0)),
            count: USize64::from(count),
            component_type: Checked::Valid(json::accessor::GenericComponentType(component)),
            extensions: None,
            extras: None,
            type_: Checked::Valid(kind),
            min: min.map(json::Value::from),
            max: max.map(json::Value::from),
            name: None,
            normalized: false,
            sparse: None,
        });
        index_u32(self.accessors.len() - 1)
    }

    fn material(&mut self, material: Material) -> u32 {
        if let Some(index) = self.material_index.get(&material) {
            return *index;
        }
        self.materials.push(json::Material {
            name: Some(material.name().to_owned()),
            pbr_metallic_roughness: json::material::PbrMetallicRoughness {
                base_color_factor: json::material::PbrBaseColorFactor(material.base_color()),
                metallic_factor: json::material::StrengthFactor(0.0),
                roughness_factor: json::material::StrengthFactor(0.9),
                ..Default::default()
            },
            ..Default::default()
        });
        let index = index_u32(self.materials.len() - 1);
        self.material_index.insert(material, index);
        index
    }

    fn add_mesh(&mut self, id: &ElementId, name: &str, material: Material, mesh: &MeshBuilder, collision: bool) {
        if mesh.is_empty() {
            return;
        }
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for position in &mesh.positions {
            for axis in 0..3 {
                min[axis] = min[axis].min(position[axis]);
                max[axis] = max[axis].max(position[axis]);
            }
        }
        let positions = self.push_view(
            bytemuck_f32(mesh.positions.as_flattened()).as_slice(),
            json::buffer::Target::ArrayBuffer,
        );
        let normals = self.push_view(
            bytemuck_f32(mesh.normals.as_flattened()).as_slice(),
            json::buffer::Target::ArrayBuffer,
        );
        let uvs = self.push_view(
            bytemuck_f32(mesh.uvs.as_flattened()).as_slice(),
            json::buffer::Target::ArrayBuffer,
        );
        let indices: Vec<u8> = mesh.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
        let indices = self.push_view(&indices, json::buffer::Target::ElementArrayBuffer);

        let count = mesh.positions.len();
        let position = self.push_accessor(
            positions,
            count,
            ComponentType::F32,
            Type::Vec3,
            Some(min.to_vec()),
            Some(max.to_vec()),
        );
        let normal = self.push_accessor(normals, count, ComponentType::F32, Type::Vec3, None, None);
        let uv = self.push_accessor(uvs, count, ComponentType::F32, Type::Vec2, None, None);
        let index = self.push_accessor(
            indices,
            mesh.indices.len(),
            ComponentType::U32,
            Type::Scalar,
            None,
            None,
        );
        let material = self.material(material);
        let colors = if collision { None } else { Some(self.push_colors(mesh)) };

        let mut pairs = vec![
            (json::mesh::Semantic::Positions, position),
            (json::mesh::Semantic::Normals, normal),
            (json::mesh::Semantic::TexCoords(0), uv),
        ];
        if let Some(colors) = colors {
            pairs.push((json::mesh::Semantic::Colors(0), colors));
        }
        let attributes = pairs
            .into_iter()
            .map(|(semantic, accessor)| (Checked::Valid(semantic), json::Index::new(accessor)))
            .collect();
        self.meshes.push(json::Mesh {
            name: Some(name.to_owned()),
            primitives: vec![json::mesh::Primitive {
                attributes,
                indices: Some(json::Index::new(index)),
                material: Some(json::Index::new(material)),
                mode: Checked::Valid(json::mesh::Mode::Triangles),
                targets: None,
                extensions: None,
                extras: None,
            }],
            weights: None,
            extensions: None,
            extras: None,
        });
        let index = index_u32(self.meshes.len() - 1);
        if collision {
            self.collision_index.insert(id.clone(), index);
        } else {
            self.mesh_index.insert(id.clone(), index);
        }
    }

    fn push_colors(&mut self, mesh: &MeshBuilder) -> u32 {
        let bytes = bytemuck_f32(mesh.colors.as_flattened());
        let view = self.push_view(&bytes, json::buffer::Target::ArrayBuffer);
        self.push_accessor(view, mesh.colors.len(), ComponentType::F32, Type::Vec4, None, None)
    }

    fn build_nodes(&mut self, tree: &ElementTree, meshes: &[ElementMesh]) {
        let placements: BTreeMap<&ElementId, &ElementMesh> = meshes.iter().map(|mesh| (&mesh.id, mesh)).collect();
        let mut node_of: BTreeMap<ElementId, u32> = BTreeMap::new();
        // Parents are not guaranteed to sort before children, so create all nodes first, then link.
        for element in tree.iter() {
            let placement = placements.get(&element.id).copied();
            let mut node = json::Node {
                name: Some(element.name.clone()),
                mesh: self.mesh_index.get(&element.id).map(|index| json::Index::new(*index)),
                extras: element_extras(element),
                ..empty_node()
            };
            if let Some(placement) = placement {
                apply_transform(&mut node, placement);
            }
            self.nodes.push(node);
            node_of.insert(element.id.clone(), index_u32(self.nodes.len() - 1));
        }
        for element in tree.iter() {
            let index = node_of[&element.id];
            match element.parent.as_ref().and_then(|parent| node_of.get(parent)) {
                Some(parent) => self.nodes[*parent as usize]
                    .children
                    .get_or_insert_with(Vec::new)
                    .push(json::Index::new(index)),
                None => self.roots.push(index),
            }
        }
        for element in tree.iter() {
            let Some(mesh) = self.collision_index.get(&element.id) else {
                continue;
            };
            let collision_node = json::Node {
                name: Some(format!("{}-colonly", element.name)),
                mesh: Some(json::Index::new(*mesh)),
                ..empty_node()
            };
            let mut collision_node = collision_node;
            if let Some(placement) = placements.get(&element.id) {
                apply_transform(&mut collision_node, placement);
            }
            self.nodes.push(collision_node);
            let collision = index_u32(self.nodes.len() - 1);
            self.nodes[node_of[&element.id] as usize]
                .children
                .get_or_insert_with(Vec::new)
                .push(json::Index::new(collision));
        }
    }

    fn finish(mut self) -> Result<Vec<u8>, Error> {
        let buffer_len = self.buffer.len();
        let root = json::Root {
            asset: json::Asset {
                generator: Some("ProceduraSuite".to_owned()),
                version: "2.0".to_owned(),
                ..Default::default()
            },
            buffers: vec![json::Buffer {
                byte_length: USize64::from(buffer_len),
                uri: None,
                name: None,
                extensions: None,
                extras: None,
            }],
            buffer_views: self.views,
            accessors: self.accessors,
            meshes: self.meshes,
            materials: self.materials,
            nodes: self.nodes,
            scenes: vec![json::Scene {
                nodes: self.roots.iter().map(|index| json::Index::new(*index)).collect(),
                name: Some("Building".to_owned()),
                extensions: None,
                extras: None,
            }],
            scene: Some(json::Index::new(0)),
            ..Default::default()
        };
        let mut json_bytes = json::serialize::to_vec(&root).map_err(Error::Serialize)?;
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }
        while !self.buffer.len().is_multiple_of(4) {
            self.buffer.push(0);
        }
        let total = 12 + 8 + json_bytes.len() + 8 + self.buffer.len();
        let total = u32::try_from(total).map_err(|_| Error::TooLarge)?;
        let mut glb = Vec::with_capacity(total as usize);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2_u32.to_le_bytes());
        glb.extend_from_slice(&total.to_le_bytes());
        glb.extend_from_slice(&index_u32(json_bytes.len()).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(&json_bytes);
        glb.extend_from_slice(&index_u32(self.buffer.len()).to_le_bytes());
        glb.extend_from_slice(b"BIN\0");
        glb.extend_from_slice(&self.buffer);
        Ok(glb)
    }
}

fn bytemuck_f32(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

fn empty_node() -> json::Node {
    json::Node {
        camera: None,
        children: None,
        extensions: None,
        extras: None,
        matrix: None,
        mesh: None,
        name: None,
        rotation: None,
        scale: None,
        skin: None,
        translation: None,
        weights: None,
    }
}

fn apply_transform(node: &mut json::Node, placement: &ElementMesh) {
    if placement.transform == glam::DAffine3::IDENTITY {
        return;
    }
    let (_, rotation, translation) = DMat4::from(placement.transform).to_scale_rotation_translation();
    node.translation = Some(translation.as_vec3().to_array());
    node.rotation = Some(json::scene::UnitQuaternion(rotation.as_quat().to_array()));
}

fn element_extras(element: &Element) -> json::Extras {
    let params: serde_json::Map<String, serde_json::Value> = element
        .params
        .iter()
        .map(|(key, value)| {
            let value = match value {
                Value::Float(value) => serde_json::json!(value),
                Value::Int(value) => serde_json::json!(value),
                Value::Bool(value) => serde_json::json!(value),
                Value::Text(value) => serde_json::json!(value),
            };
            (key.clone(), value)
        })
        .collect();
    let extras = serde_json::json!({ "procedura": { "id": format!("{:?}", element.id), "kind": format!("{:?}", element.kind), "params": params } });
    serde_json::value::RawValue::from_string(extras.to_string()).ok()
}

#[cfg(test)]
mod tests {
    use procedura_arch::build_meshes;
    use procedura_core::Generator;
    use procedura_style_medieval::{HutGenerator, default_hut_recipe};

    use super::*;

    fn hut_glb() -> Vec<u8> {
        let tree = HutGenerator.generate(&default_hut_recipe(1)).expect("generate");
        export_glb(&tree, &build_meshes(&tree), Profile::GodotFpp).expect("export")
    }

    #[test]
    fn glb_container_is_well_formed() {
        let glb = hut_glb();
        assert_eq!(&glb[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes(glb[4..8].try_into().expect("4 bytes")), 2);
        assert_eq!(
            u32::from_le_bytes(glb[8..12].try_into().expect("4 bytes")) as usize,
            glb.len()
        );
        let json_len = u32::from_le_bytes(glb[12..16].try_into().expect("4 bytes")) as usize;
        assert_eq!(&glb[16..20], b"JSON");
        let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + json_len]).expect("valid JSON");
        assert_eq!(json["asset"]["version"], "2.0");
        assert_eq!(json["materials"].as_array().map(Vec::len), Some(5));
    }

    #[test]
    fn walls_and_floor_get_collision_nodes() {
        let glb = hut_glb();
        let json_len = u32::from_le_bytes(glb[12..16].try_into().expect("4 bytes")) as usize;
        let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + json_len]).expect("valid JSON");
        let nodes = json["nodes"].as_array().expect("nodes");
        let collision = nodes
            .iter()
            .filter(|node| node["name"].as_str().is_some_and(|name| name.ends_with("-colonly")))
            .count();
        assert_eq!(collision, 6, "five walls and one floor");
    }

    #[test]
    fn door_leaf_is_a_pivoted_node() {
        let glb = hut_glb();
        let json_len = u32::from_le_bytes(glb[12..16].try_into().expect("4 bytes")) as usize;
        let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + json_len]).expect("valid JSON");
        let leaf = json["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .find(|node| node["name"] == "Skrzydło drzwi")
            .expect("door leaf node");
        assert!(leaf["translation"].is_array());
    }
}
