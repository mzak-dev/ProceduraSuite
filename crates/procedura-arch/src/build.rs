//! Turning an element tree into meshes.
//!
//! Visual style: low-poly but hand-built. Walls are courses of octagonal logs with protruding corner joints,
//! roofs are stepped rows of thatch with a ridge cap, plinths are rows of irregular fieldstones.

use std::f64::consts::{PI, TAU};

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
    /// Simplified collision geometry for walking, in the same frame as `mesh`; `None` for no collision.
    pub collision: Option<MeshBuilder>,
}

/// Builds the meshes of all visible elements that have geometry, in element id order.
pub fn build_meshes(tree: &ElementTree) -> Vec<ElementMesh> {
    let mut meshes = Vec::new();
    for element in tree.iter().filter(|element| !element.hidden) {
        let built = match element.kind {
            ElementKind::Wall => wall(tree, element),
            ElementKind::Opening => opening_frame(tree, element),
            ElementKind::Slab => slab(element),
            ElementKind::Roof => roof(element),
            ElementKind::Part if element.flag("leaf") == Some(true) => door_leaf(tree, element),
            ElementKind::Part if element.flag("gable") == Some(true) => gable(element),
            ElementKind::Part if element.flag("rubble") == Some(true) => rubble(element),
            ElementKind::Part => part(element),
            _ => None,
        };
        if let Some(mesh) = built {
            meshes.push(mesh);
        }
    }
    meshes
}

/// Deterministic noise in `[0, 1)` from a seed and an index (splitmix-style integer hash).
fn noise(seed: u64, index: u64) -> f64 {
    let mut value = seed ^ index.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    #[expect(clippy::cast_precision_loss, reason = "only the top 53 bits are used")]
    let unit = (value >> 11) as f64 / (1_u64 << 53) as f64;
    unit
}

/// Stable seed of an element: its id hashed together with the optional `seed` parameter set by the generator.
fn seed_of(element: &Element) -> u64 {
    let hash = format!("{:?}", element.id)
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "seed is a small non-negative integer"
    )]
    let recipe_seed = element.float("seed").unwrap_or(0.0) as u64;
    hash ^ recipe_seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Narrows a colour factor to `f32`.
#[expect(clippy::cast_possible_truncation, reason = "colour factors are near 1.0")]
fn shade(value: f64) -> f32 {
    value as f32
}

fn jitter(seed: u64, index: u64, amount: f64) -> f64 {
    1.0 + (noise(seed, index) - 0.5) * 2.0 * amount
}

fn material_of(element: &Element, default: Material) -> Material {
    element.text(keys::MATERIAL).map_or(default, Material::from_name)
}

fn element_mesh(
    element: &Element,
    material: Material,
    mesh: MeshBuilder,
    collision: Option<MeshBuilder>,
) -> ElementMesh {
    ElementMesh {
        id: element.id.clone(),
        kind: element.kind,
        name: element.name.clone(),
        material,
        mesh,
        transform: DAffine3::IDENTITY,
        collision,
    }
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

/// An opening cut into a wall, in wall-local metres: `u` along the wall, `v` above the wall base.
#[derive(Debug, Clone, Copy)]
struct Cut {
    start: f64,
    end: f64,
    sill: f64,
    top: f64,
}

fn cuts_of(tree: &ElementTree, wall: &Element, direction: DVec3, length: f64) -> Vec<Cut> {
    let mut cuts: Vec<Cut> = tree
        .children(&wall.id)
        .filter(|child| child.kind == ElementKind::Opening && !child.hidden)
        .filter_map(|opening| {
            let along = opening.float(keys::ALONG)? + opening.offset.dot(direction);
            let half_width = opening.float(keys::WIDTH)? / 2.0;
            let sill = opening.float(keys::SILL).unwrap_or(0.0);
            let top = sill + opening.float(keys::OPENING_HEIGHT)?;
            Some(Cut {
                start: (along - half_width).max(0.0),
                end: (along + half_width).min(length),
                sill,
                top,
            })
        })
        .collect();
    cuts.sort_by(|left, right| left.start.total_cmp(&right.start));
    cuts
}

fn wall(tree: &ElementTree, wall: &Element) -> Option<ElementMesh> {
    let (frame, length) = wall_frame(wall)?;
    let height = wall.float(keys::HEIGHT)?;
    let thickness = wall.float(keys::THICKNESS)?;
    let base = wall.float(keys::BASE).unwrap_or(0.0);
    let cuts = cuts_of(tree, wall, frame.matrix3.x_axis, length);

    // Collision: plain boxes around the openings.
    let mut collision = MeshBuilder::new();
    let mut piece = |u0: f64, u1: f64, v0: f64, v1: f64| {
        if u1 - u0 > 1e-6 && v1 - v0 > 1e-6 {
            collision.add_box(
                DVec3::new(u0, base + v0, -thickness / 2.0),
                DVec3::new(u1, base + v1, thickness / 2.0),
                &frame,
            );
        }
    };
    let mut cursor = 0.0;
    for cut in &cuts {
        piece(cursor, cut.start, 0.0, height);
        piece(cut.start, cut.end, 0.0, cut.sill);
        piece(cut.start, cut.end, cut.top, height);
        cursor = cursor.max(cut.end);
    }
    piece(cursor, length, 0.0, height);

    let mesh = log_courses(wall, &frame, length, height, thickness, base, &cuts);
    Some(element_mesh(
        wall,
        material_of(wall, Material::Log),
        mesh,
        Some(collision),
    ))
}

/// Courses of octagonal logs, split at openings, running past the wall ends for corner joints.
fn log_courses(
    wall: &Element,
    frame: &DAffine3,
    length: f64,
    height: f64,
    diameter: f64,
    base: f64,
    cuts: &[Cut],
) -> MeshBuilder {
    const SIDES: u32 = 8;
    let seed = seed_of(wall);
    let protrude = wall.float(keys::PROTRUDE).unwrap_or(0.0);
    let phase = wall.float(keys::PHASE).unwrap_or(0.0);
    let radius = diameter / 2.0;
    let step = diameter * 0.86;
    let across = frame.matrix3.z_axis.normalize_or_zero();
    let along = frame.matrix3.x_axis;
    // Local frame of a log: X across the wall, Y up, Z along the wall (right-handed).
    let log_matrix = DMat3::from_cols(-across, DVec3::Y, along);

    let mut mesh = MeshBuilder::new();
    let mut course = 0_u64;
    let mut centre = radius + phase * step / 2.0;
    while centre + radius <= height + 0.02 {
        let (low, high) = (centre - radius, centre + radius);
        let mut spans = vec![(-protrude, length + protrude)];
        for cut in cuts.iter().filter(|cut| cut.sill < high && cut.top > low) {
            spans = spans
                .into_iter()
                .flat_map(|(start, end)| {
                    if cut.end <= start || cut.start >= end {
                        vec![(start, end)]
                    } else {
                        vec![(start, cut.start.max(start)), (cut.end.min(end), end)]
                    }
                })
                .collect();
        }
        for (index, (start, end)) in spans.into_iter().enumerate() {
            let span_seed = seed ^ (course << 8) ^ index as u64;
            let (start, end) = (
                start - noise(span_seed, 1) * 0.06 * f64::from(u8::from(start < 0.0)),
                end + noise(span_seed, 2) * 0.06 * f64::from(u8::from(end > length)),
            );
            if end - start < 0.12 {
                continue;
            }
            let log_radius = radius * jitter(span_seed, 3, 0.05);
            let polygon: Vec<DVec2> = (0..SIDES)
                .map(|corner| {
                    let angle = (f64::from(corner) + 0.5) * TAU / f64::from(SIDES);
                    DVec2::new(angle.cos(), angle.sin()) * log_radius
                })
                .collect();
            let origin = frame.transform_point3(DVec3::new(
                start,
                base + centre + (noise(span_seed, 4) - 0.5) * 0.02,
                0.0,
            ));
            let transform = DAffine3 {
                matrix3: log_matrix,
                translation: origin,
            };
            let brightness = shade(jitter(span_seed, 5, 0.14) - 0.12);
            let warm = shade(jitter(span_seed, 6, 0.05));
            mesh.set_tint([brightness * warm, brightness, brightness / warm]);
            mesh.add_extrusion(&polygon, 0.0, end - start, &transform);
        }
        course += 1;
        centre += step;
    }
    mesh
}

/// Door or window frame: two posts, a lintel, and for windows a sill board.
fn opening_frame(tree: &ElementTree, opening: &Element) -> Option<ElementMesh> {
    let wall = tree.element(opening.parent.as_ref()?)?;
    let (frame, _) = wall_frame(wall)?;
    let thickness = wall.float(keys::THICKNESS)? + 0.07;
    let base = wall.float(keys::BASE).unwrap_or(0.0);
    let along = opening.float(keys::ALONG)? + opening.offset.dot(frame.matrix3.x_axis);
    let half_width = opening.float(keys::WIDTH)? / 2.0;
    let sill = base + opening.float(keys::SILL).unwrap_or(0.0);
    let top = sill + opening.float(keys::OPENING_HEIGHT)?;
    let board = 0.09;
    let (left, right) = (along - half_width, along + half_width);
    let half = thickness / 2.0;
    let is_window = opening.text("opening_kind") == Some("window");

    let mut mesh = MeshBuilder::new();
    mesh.add_box(
        DVec3::new(left - board, sill, -half),
        DVec3::new(left, top, half),
        &frame,
    );
    mesh.add_box(
        DVec3::new(right, sill, -half),
        DVec3::new(right + board, top, half),
        &frame,
    );
    mesh.add_box(
        DVec3::new(left - board, top, -half),
        DVec3::new(right + board, top + board, half),
        &frame,
    );
    if is_window {
        mesh.add_box(
            DVec3::new(left - board, sill - board * 0.7, -half - 0.03),
            DVec3::new(right + board, sill, half + 0.03),
            &frame,
        );
    }
    Some(element_mesh(
        opening,
        material_of(opening, Material::Planks),
        mesh,
        None,
    ))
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
    Some(element_mesh(
        element,
        material_of(element, Material::Clay),
        mesh.clone(),
        Some(mesh),
    ))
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
    Some(element_mesh(element, material_of(element, Material::Clay), mesh, None))
}

/// A row of irregular fieldstones along the longer side of the part's footprint.
fn rubble(element: &Element) -> Option<ElementMesh> {
    let centre = DVec3::new(element.float(keys::CX)?, 0.0, element.float(keys::CZ)?) + element.offset;
    let (size_x, size_z) = (element.float(keys::SIZE_X)?, element.float(keys::SIZE_Z)?);
    let height = element.float(keys::HEIGHT)?;
    let base = element.float(keys::BASE).unwrap_or(0.0);
    let seed = seed_of(element);
    let along_x = size_x >= size_z;
    let (length, depth) = if along_x { (size_x, size_z) } else { (size_z, size_x) };

    let mut mesh = MeshBuilder::new();
    let mut cursor = -length / 2.0;
    let mut index = 0_u64;
    while cursor < length / 2.0 - 0.05 {
        let width = (0.4 + noise(seed, index) * 0.45).min(length / 2.0 - cursor);
        let stone_height = height * jitter(seed, index + 100, 0.18);
        let stone_depth = depth * jitter(seed, index + 200, 0.08);
        let yaw = (noise(seed, index + 300) - 0.5) * 0.18;
        let along_offset = cursor + width / 2.0;
        let local = if along_x {
            DVec3::new(along_offset, 0.0, 0.0)
        } else {
            DVec3::new(0.0, 0.0, along_offset)
        };
        let transform = DAffine3::from_rotation_translation(DQuat::from_rotation_y(yaw), centre + local);
        let grey = shade(jitter(seed, index + 400, 0.16));
        mesh.set_tint([grey, grey, grey * 0.97]);
        let (hx, hz) = if along_x {
            (width / 2.0, stone_depth / 2.0)
        } else {
            (stone_depth / 2.0, width / 2.0)
        };
        mesh.add_box(
            DVec3::new(-hx, base, -hz),
            DVec3::new(hx, base + stone_height, hz),
            &transform,
        );
        cursor += width * 0.97;
        index += 1;
    }
    Some(element_mesh(element, material_of(element, Material::Stone), mesh, None))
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
    // Vertical planks with small gaps read as a plank door even at low poly.
    let mut mesh = MeshBuilder::new();
    let planks = 5_u32;
    let plank_width = (u1 - u0) / f64::from(planks);
    let seed = seed_of(leaf);
    for plank in 0..planks {
        let start = u0 + f64::from(plank) * plank_width;
        let shade = shade(jitter(seed, u64::from(plank), 0.12));
        mesh.set_tint([shade, shade, shade]);
        mesh.add_box(
            DVec3::new(start + 0.004, 0.0, -thickness / 2.0),
            DVec3::new(start + plank_width - 0.004, height, thickness / 2.0),
            &DAffine3::IDENTITY,
        );
    }
    let mut element = element_mesh(leaf, material_of(leaf, Material::Planks), mesh, None);
    element.transform = transform;
    Some(element)
}

/// Triangular end of a gable roof, closed with vertical planks.
fn gable(element: &Element) -> Option<ElementMesh> {
    let centre = DVec3::new(element.float(keys::CX)?, 0.0, element.float(keys::CZ)?) + element.offset;
    let depth = element.float(keys::SIZE_Z)?;
    let pitch = element.float(keys::PITCH)?.to_radians();
    let eave_y = element.float(keys::EAVE_Y)?;
    let thickness = element.float(keys::THICKNESS)?;
    let rise = depth / 2.0 * pitch.tan();
    let drop = element.float("drop").unwrap_or(0.0);
    let outline = [
        DVec2::new(-depth / 2.0, -drop),
        DVec2::new(depth / 2.0, -drop),
        DVec2::new(depth / 2.0, 0.0),
        DVec2::new(0.0, rise),
        DVec2::new(-depth / 2.0, 0.0),
    ];
    // Local X maps to world -Z, local Z to world X; this keeps handedness.
    let matrix = DMat3::from_cols(DVec3::NEG_Z, DVec3::Y, DVec3::X);
    let transform = DAffine3 {
        matrix3: matrix,
        translation: DVec3::new(centre.x, eave_y, centre.z),
    };
    let mut mesh = MeshBuilder::new();
    mesh.add_extrusion(&outline, -thickness / 2.0, thickness / 2.0, &transform);
    Some(element_mesh(
        element,
        material_of(element, Material::Planks),
        mesh,
        None,
    ))
}

/// Gable roof with its ridge along X: rows of thatch stepping down each slope, plus a ridge cap.
fn roof(element: &Element) -> Option<ElementMesh> {
    const ROWS: u32 = 7;
    let centre = DVec3::new(element.float(keys::CX)?, 0.0, element.float(keys::CZ)?) + element.offset;
    let (length, depth) = (element.float(keys::SIZE_X)?, element.float(keys::SIZE_Z)?);
    let pitch = element.float(keys::PITCH)?.to_radians();
    let overhang = element.float(keys::OVERHANG).unwrap_or(0.3);
    let eave_y = element.float(keys::EAVE_Y)?;
    let seed = seed_of(element);

    let rise = depth / 2.0 * pitch.tan();
    let slope_length = (depth / 2.0 + overhang) / pitch.cos();
    let row_length = slope_length / f64::from(ROWS);
    let ridge = centre + DVec3::new(0.0, eave_y + rise, 0.0);
    let half_length = length / 2.0 + overhang;
    let mut mesh = MeshBuilder::new();
    for (side, back) in [false, true].into_iter().enumerate() {
        let facing = if back {
            DQuat::from_rotation_y(PI)
        } else {
            DQuat::IDENTITY
        };
        let slope = DAffine3::from_rotation_translation(facing * DQuat::from_rotation_x(pitch), ridge);
        for row in 0..ROWS {
            let fraction = f64::from(row) / f64::from(ROWS - 1);
            let row_seed = seed ^ (side as u64) << 16 ^ u64::from(row);
            // Rows tilt a few degrees more than the slope, so each lower edge steps out over the next row.
            let tilt = DAffine3::from_rotation_translation(
                DQuat::from_rotation_x(0.07),
                DVec3::new(0.0, -0.02 * fraction, f64::from(row) * row_length),
            );
            let thickness = 0.10 + 0.16 * fraction * fraction;
            let trim = noise(row_seed, 1) * 0.18 * fraction;
            let shade = shade(0.88 + fraction * 0.08 + noise(row_seed, 2) * 0.12);
            mesh.set_tint([shade, shade * 0.98, shade * 0.92]);
            mesh.add_box(
                DVec3::new(-half_length + trim, -thickness, 0.0),
                DVec3::new(
                    half_length - noise(row_seed, 3) * 0.18 * fraction,
                    0.0,
                    row_length * 1.12,
                ),
                &(slope * tilt),
            );
        }
    }
    // Ridge cap: a small triangular prism along the ridge, local Z mapping to world X.
    let matrix = DMat3::from_cols(DVec3::NEG_Z, DVec3::Y, DVec3::X);
    let cap_transform = DAffine3 {
        matrix3: matrix,
        translation: ridge,
    };
    let cap = [DVec2::new(-0.28, -0.12), DVec2::new(0.28, -0.12), DVec2::new(0.0, 0.2)];
    mesh.set_tint([0.8, 0.76, 0.62]);
    mesh.add_extrusion(&cap, -half_length - 0.08, half_length + 0.08, &cap_transform);
    Some(element_mesh(
        element,
        material_of(element, Material::Thatch),
        mesh,
        None,
    ))
}
