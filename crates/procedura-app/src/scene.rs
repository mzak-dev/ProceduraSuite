//! Bevy scene: lights, ground, and the building meshes rebuilt from the document.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraOutputMode, ClearColorConfig};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{
    AmbientLight, Assets, Camera, Camera2d, Camera3d, ClearColor, Color, Commands, Component, DirectionalLight, Entity,
    LinearRgba, Mesh, Mesh3d, MeshMaterial3d, Meshable, Plane3d, Quat, Query, ResMut, StandardMaterial, Transform,
    Vec3, With,
};
use bevy::render::render_resource::BlendState;
use bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};
use glam::DMat4;
use procedura_arch::{ElementMesh, MeshBuilder, build_meshes};
use procedura_core::ElementId;

use crate::editor::Editor;
use crate::orbit::Orbit;
use crate::view::View;

/// Pale sage sky and ground of the editor backdrop.
pub(crate) const DAY_SKY: Color = Color::srgb(0.84, 0.88, 0.84);
const NIGHT_SKY: Color = Color::srgb(0.07, 0.09, 0.14);
const GROUND: Color = Color::srgb(0.74, 0.79, 0.70);

/// Marks entities that belong to the generated building, so they can be replaced on rebuild.
#[derive(Debug, Component)]
pub(crate) struct BuildingPart;

/// The element an entity was built from.
#[derive(Debug, Component)]
#[expect(dead_code, reason = "read by picking once the viewport supports selection")]
pub(crate) struct ElementTag(pub(crate) ElementId);

pub(crate) fn setup_scene(
    mut commands: Commands<'_, '_>,
    mut egui_settings: ResMut<'_, EguiGlobalSettings>,
    mut meshes: ResMut<'_, Assets<Mesh>>,
    mut materials: ResMut<'_, Assets<StandardMaterial>>,
) {
    // Egui gets its own camera so the 3D camera can be limited to the area under the ribbon.
    egui_settings.auto_create_primary_context = false;
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..Default::default()
        },
    ));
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
            base_color: GROUND,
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
    mut view: ResMut<'_, View>,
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
    let parts = build_meshes(editor.document.tree());
    view.triangles = parts.iter().map(|part| part.mesh.indices.len() / 3).sum();
    for part in parts {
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

/// Applies the shadow and day/night toggles to the lights and the backdrop.
pub(crate) fn apply_view(
    view: bevy::prelude::Res<'_, View>,
    mut clear: ResMut<'_, ClearColor>,
    mut lights: Query<'_, '_, &mut DirectionalLight>,
    mut ambient: Query<'_, '_, &mut AmbientLight>,
) {
    if !bevy::prelude::DetectChanges::is_changed(&view) {
        return;
    }
    clear.0 = if view.night { NIGHT_SKY } else { DAY_SKY };
    for mut light in &mut lights {
        light.shadow_maps_enabled = view.shadows;
        light.illuminance = if view.night { 900.0 } else { 7_500.0 };
    }
    for mut light in &mut ambient {
        light.brightness = if view.night { 60.0 } else { 260.0 };
    }
}

/// Limits the 3D camera to the viewport area left by the shell bars.
pub(crate) fn fit_camera(
    view: bevy::prelude::Res<'_, View>,
    windows: Query<'_, '_, &bevy::window::Window, With<bevy::window::PrimaryWindow>>,
    mut cameras: Query<'_, '_, &mut Camera, With<Orbit>>,
) {
    let (Ok(window), Ok(mut camera)) = (windows.single(), cameras.single_mut()) else {
        return;
    };
    let rect = view.viewport;
    let scale = window.scale_factor();
    let (width, height) = (window.physical_width(), window.physical_height());
    camera.is_active = rect.is_positive() && width > 16 && height > 16;
    if camera.is_active {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "points to physical pixels"
        )]
        let pixels = |points: f32| (points * scale) as u32;
        let x = pixels(rect.left()).min(width - 8);
        let y = pixels(rect.top()).min(height - 8);
        let size = bevy::prelude::UVec2::new(
            pixels(rect.width()).clamp(8, width - x),
            pixels(rect.height()).clamp(8, height - y),
        );
        camera.viewport = Some(bevy::camera::Viewport {
            physical_position: bevy::prelude::UVec2::new(x, y),
            physical_size: size,
            ..Default::default()
        });
    }
}
