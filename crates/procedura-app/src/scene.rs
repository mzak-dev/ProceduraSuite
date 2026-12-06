//! Bevy scene: lights, ground, and the building meshes rebuilt from the document.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{
    Assets, Camera3d, Color, Commands, Component, DirectionalLight, Entity, LinearRgba, Mesh, Mesh3d, MeshMaterial3d,
    Meshable, Plane3d, Quat, Query, ResMut, StandardMaterial, Transform, Vec3, With,
};
use glam::DMat4;
use procedura_arch::{ElementMesh, MeshBuilder, build_meshes};
use procedura_core::ElementId;

use crate::editor::Editor;
use crate::orbit::Orbit;

/// Marks entities that belong to the generated building, so they can be replaced on rebuild.
#[derive(Debug, Component)]
pub(crate) struct BuildingPart;

/// The element an entity was built from.
#[derive(Debug, Component)]
#[expect(dead_code, reason = "read by picking once the viewport supports selection")]
pub(crate) struct ElementTag(pub(crate) ElementId);

pub(crate) fn setup_scene(
    mut commands: Commands<'_, '_>,
    mut meshes: ResMut<'_, Assets<Mesh>>,
    mut materials: ResMut<'_, Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Transform::default(),
        Orbit {
            target: Vec3::new(0.0, 1.2, 0.0),
            yaw: 0.6,
            pitch: 0.35,
            distance: 15.0,
        },
        bevy::prelude::AmbientLight {
            color: Color::srgb(0.75, 0.82, 0.95),
            brightness: 260.0,
            ..Default::default()
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 7_500.0,
            shadow_maps_enabled: true,
            ..Default::default()
        },
        Transform::from_rotation(Quat::from_euler(bevy::prelude::EulerRot::XYZ, -0.9, 0.7, 0.0)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(80.0, 80.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.40, 0.19),
            perceptual_roughness: 1.0,
            ..Default::default()
        })),
        Transform::from_xyz(0.0, -0.001, 0.0),
    ));
}

fn to_bevy_mesh(builder: &MeshBuilder) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, builder.positions.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, builder.normals.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, builder.uvs.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, builder.colors.clone());
    mesh.insert_indices(Indices::U32(builder.indices.clone()));
    mesh
}

fn placement(part: &ElementMesh) -> Transform {
    Transform::from_matrix(DMat4::from(part.transform).as_mat4())
}

/// Replaces the building entities when the document changed.
pub(crate) fn rebuild_scene(
    mut commands: Commands<'_, '_>,
    mut editor: ResMut<'_, Editor>,
    mut meshes: ResMut<'_, Assets<Mesh>>,
    mut materials: ResMut<'_, Assets<StandardMaterial>>,
    old: Query<'_, '_, Entity, With<BuildingPart>>,
) {
    if !editor.dirty {
        return;
    }
    editor.dirty = false;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    for part in build_meshes(editor.document.tree()) {
        let [r, g, b, a] = part.material.base_color();
        let selected = editor.selected.as_ref() == Some(&part.id);
        let material = materials.add(StandardMaterial {
            base_color: Color::linear_rgba(r, g, b, a),
            perceptual_roughness: 0.95,
            emissive: if selected {
                LinearRgba::new(0.9, 0.45, 0.05, 1.0)
            } else {
                LinearRgba::BLACK
            },
            ..Default::default()
        });
        commands.spawn((
            BuildingPart,
            ElementTag(part.id.clone()),
            Mesh3d(meshes.add(to_bevy_mesh(&part.mesh))),
            MeshMaterial3d(material),
            placement(&part),
        ));
    }
}
