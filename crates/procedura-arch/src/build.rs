//! Turning an element tree into meshes.

use glam::{DAffine3, DMat3, DQuat, DVec2, DVec3};
use procedura_core::{Element, ElementId, ElementKind, ElementTree};

use crate::builder::MeshBuilder;
use crate::keys;
use crate::material::Material;

/// Mesh of one element plus how to place it.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementMesh {
    /// The element the mesh belongs to.
    pub id: ElementId,
    /// Kind of that element.
    pub kind: ElementKind,
    /// Display name.
    pub name: String,
    /// Surface material.
    pub material: Material,
    /// Geometry, in the frame given by `transform`.
    pub mesh: MeshBuilder,
    /// Placement of the mesh frame in building space; identity unless the pivot matters (door leaves).
    pub transform: DAffine3,
    /// Whether the mesh also serves as a simplified collision shape for walking.
    pub collider: bool,
}

/// Builds the meshes of all visible elements that have geometry, in element id order.
pub fn build_meshes(tree: &ElementTree) -> Vec<ElementMesh> {
    let mut meshes = Vec::new();
    for element in tree.iter().filter(|element| !element.hidden) {
        let built = match element.kind {
            ElementKind::Wall => wall(tree, element),
            ElementKind::Slab => slab(element),
            ElementKind::Roof => roof(element),
            ElementKind::Part if element.flag("leaf") == Some(true) => door_leaf(tree, element),
            ElementKind::Part => part(element),
            _ => None,
        };
        if let Some(mesh) = built {
            meshes.push(mesh);
        }
    }
    meshes
}

fn material_of(element: &Element, default: Material) -> Material {
    element.text(keys::MATERIAL).map_or(default, Material::from_name)
}

/// Frame of a wall: local X along the wall, Y up, Z across; origin at the wall start. Also the wall length.
fn wall_frame(wall: &Element) -> Option<(DAffine3, f64)> {
    let start = DVec3::new(wall.float(keys::X0)?, 0.0, wall.float(keys::Z0)?) + wall.offset;
    let end = DVec3::new(wall.float(keys::X1)?, 0.0, wall.float(keys::Z1)?) + wall.offset;
    let along = end - start;
    let length = along.length();
    let direction = along.try_normalize()?;
    let matrix = DMat3::from_cols(direction, DVec3::Y, direction.cross(DVec3::Y));
    Some((
        DAffine3 {
            matrix3: matrix,
            translation: start,
        },
        length,
    ))
}

fn wall(tree: &ElementTree, wall: &Element) -> Option<ElementMesh> {
    let (frame, length) = wall_frame(wall)?;
    let height = wall.float(keys::HEIGHT)?;
    let half_thickness = wall.float(keys::THICKNESS)? / 2.0;
    let base = wall.float(keys::BASE).unwrap_or(0.0);
    let (_, direction) = (frame.translation, frame.matrix3.x_axis);

    let mut openings: Vec<(f64, f64, f64, f64)> = tree
        .children(&wall.id)
        .filter(|child| child.kind == ElementKind::Opening && !child.hidden)
        .filter_map(|opening| {
            let along = opening.float(keys::ALONG)? + opening.offset.dot(direction);
            let half_width = opening.float(keys::WIDTH)? / 2.0;
            let sill = opening.float(keys::SILL).unwrap_or(0.0);
            let top = sill + opening.float(keys::OPENING_HEIGHT)?;
            Some((
                (along - half_width).max(0.0),
                (along + half_width).min(length),
                sill,
                top,
            ))
        })
        .collect();
    openings.sort_by(|left, right| left.0.total_cmp(&right.0));

    let mut mesh = MeshBuilder::new();
    let mut piece = |u0: f64, u1: f64, v0: f64, v1: f64| {
        if u1 - u0 > 1e-6 && v1 - v0 > 1e-6 {
            mesh.add_box(
                DVec3::new(u0, base + v0, -half_thickness),
                DVec3::new(u1, base + v1, half_thickness),
                &frame,
            );
        }
    };
    let mut cursor = 0.0;
    for (start, end, sill, top) in openings {
        piece(cursor, start, 0.0, height);
        piece(start, end, 0.0, sill);
        piece(start, end, top, height);
        cursor = cursor.max(end);
    }
    piece(cursor, length, 0.0, height);
    Some(ElementMesh {
        id: wall.id.clone(),
        kind: wall.kind,
        name: wall.name.clone(),
        material: material_of(wall, Material::Log),
        mesh,
        transform: DAffine3::IDENTITY,
        collider: true,
    })
}

fn slab(element: &Element) -> Option<ElementMesh> {
    let centre = DVec3::new(element.float(keys::CX)?, 0.0, element.float(keys::CZ)?) + element.offset;
    let half = DVec3::new(
        element.float(keys::SIZE_X)? / 2.0,
        0.0,
        element.float(keys::SIZE_Z)? / 2.0,
    );
    let thickness = element.float(keys::THICKNESS)?;
    let base = element.float(keys::BASE).unwrap_or(0.0);
    let mut mesh = MeshBuilder::new();
    mesh.add_box(
        DVec3::new(-half.x, base - thickness, -half.z),
        DVec3::new(half.x, base, half.z),
        &DAffine3::from_translation(centre),
    );
    Some(ElementMesh {
        id: element.id.clone(),
        kind: element.kind,
        name: element.name.clone(),
        material: material_of(element, Material::Clay),
        mesh,
        transform: DAffine3::IDENTITY,
        collider: true,
    })
}

fn part(element: &Element) -> Option<ElementMesh> {
    let centre = DVec3::new(element.float(keys::CX)?, 0.0, element.float(keys::CZ)?) + element.offset;
    let half = DVec3::new(
        element.float(keys::SIZE_X)? / 2.0,
        0.0,
        element.float(keys::SIZE_Z)? / 2.0,
    );
    let height = element.float(keys::HEIGHT)?;
    let base = element.float(keys::BASE).unwrap_or(0.0);
    let mut mesh = MeshBuilder::new();
    mesh.add_box(
        DVec3::new(-half.x, base, -half.z),
        DVec3::new(half.x, base + height, half.z),
        &DAffine3::from_translation(centre),
    );
    Some(ElementMesh {
        id: element.id.clone(),
        kind: element.kind,
        name: element.name.clone(),
        material: material_of(element, Material::Clay),
        mesh,
        transform: DAffine3::IDENTITY,
        collider: false,
    })
}

/// A door leaf hangs on its opening's hinge: the mesh is local to the hinge and the node transform places it.
fn door_leaf(tree: &ElementTree, leaf: &Element) -> Option<ElementMesh> {
    let opening = tree.element(leaf.parent.as_ref()?)?;
    let wall = tree.element(opening.parent.as_ref()?)?;
    let (frame, _) = wall_frame(wall)?;
    let along = opening.float(keys::ALONG)? + opening.offset.dot(frame.matrix3.x_axis);
    let width = opening.float(keys::WIDTH)?;
    let height = opening.float(keys::OPENING_HEIGHT)?;
    let sill = opening.float(keys::SILL).unwrap_or(0.0) + wall.float(keys::BASE).unwrap_or(0.0);
    let side = leaf.float(keys::HINGE_SIDE).unwrap_or(1.0);
    let thickness = leaf.float(keys::THICKNESS).unwrap_or(0.05);

    let hinge_u = along - side * width / 2.0;
    let hinge = frame.transform_point3(DVec3::new(hinge_u, sill, 0.0));
    let transform = DAffine3 {
        matrix3: frame.matrix3,
        translation: hinge,
    };
    let (u0, u1) = if side > 0.0 { (0.0, width) } else { (-width, 0.0) };
    let mut mesh = MeshBuilder::new();
    mesh.add_box(
        DVec3::new(u0, 0.0, -thickness / 2.0),
        DVec3::new(u1, height, thickness / 2.0),
        &DAffine3::IDENTITY,
    );
    Some(ElementMesh {
        id: leaf.id.clone(),
        kind: leaf.kind,
        name: leaf.name.clone(),
        material: material_of(leaf, Material::Planks),
        mesh,
        transform,
        collider: false,
    })
}

/// Gable roof with its ridge along X, two sloped panels and two gable triangles.
fn roof(element: &Element) -> Option<ElementMesh> {
    let centre = DVec3::new(element.float(keys::CX)?, 0.0, element.float(keys::CZ)?) + element.offset;
    let (length, depth) = (element.float(keys::SIZE_X)?, element.float(keys::SIZE_Z)?);
    let pitch = element.float(keys::PITCH)?.to_radians();
    let overhang = element.float(keys::OVERHANG).unwrap_or(0.3);
    let eave_y = element.float(keys::EAVE_Y)?;
    let thickness = element.float(keys::THICKNESS).unwrap_or(0.15);
    let gable = element.float("gable_thickness").unwrap_or(0.2);

    let rise = depth / 2.0 * pitch.tan();
    let slope_length = (depth / 2.0 + overhang) / pitch.cos();
    let ridge = centre + DVec3::new(0.0, eave_y + rise, 0.0);
    let mut mesh = MeshBuilder::new();
    for back in [false, true] {
        let facing = if back {
            DQuat::from_rotation_y(std::f64::consts::PI)
        } else {
            DQuat::IDENTITY
        };
        let transform = DAffine3::from_rotation_translation(facing * DQuat::from_rotation_x(pitch), ridge);
        let half_length = length / 2.0 + overhang;
        mesh.add_box(
            DVec3::new(-half_length, -thickness, 0.0),
            DVec3::new(half_length, 0.0, slope_length),
            &transform,
        );
    }
    let triangle = [
        DVec2::new(-depth / 2.0, 0.0),
        DVec2::new(depth / 2.0, 0.0),
        DVec2::new(0.0, rise),
    ];
    for sign in [-1.0, 1.0] {
        // Local X maps to world -Z, local Z to world X; this keeps handedness.
        let matrix = DMat3::from_cols(DVec3::NEG_Z, DVec3::Y, DVec3::X);
        let x = centre.x + sign * (length / 2.0 - gable / 2.0);
        let transform = DAffine3 {
            matrix3: matrix,
            translation: DVec3::new(x, eave_y, centre.z),
        };
        mesh.add_extrusion(&triangle, -gable / 2.0, gable / 2.0, &transform);
    }
    Some(ElementMesh {
        id: element.id.clone(),
        kind: element.kind,
        name: element.name.clone(),
        material: material_of(element, Material::Thatch),
        mesh,
        transform: DAffine3::IDENTITY,
        collider: false,
    })
}
