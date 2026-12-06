//! Incremental triangle mesh construction with per-face normals and metre-scaled UVs.

use glam::{DAffine3, DVec2, DVec3};
use procedura_geom as geom;

/// An indexed triangle mesh with flat-shaded vertices.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshBuilder {
    /// Vertex positions in metres.
    pub positions: Vec<[f32; 3]>,
    /// Unit normals, one per vertex.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates in metres.
    pub uvs: Vec<[f32; 2]>,
    /// Vertex colours (RGBA), multiplied with the material colour.
    pub colors: Vec<[f32; 4]>,
    /// Triangle indices, counter-clockwise when viewed from outside.
    pub indices: Vec<u32>,
    tint: [f32; 3],
}

impl Default for MeshBuilder {
    fn default() -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
            tint: [1.0; 3],
        }
    }
}

impl MeshBuilder {
    /// Creates an empty mesh.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the vertex colour multiplier for everything added from now on; channels are clamped to `0..=1` as glTF
    /// requires.
    pub fn set_tint(&mut self, tint: [f32; 3]) {
        self.tint = tint.map(|channel| channel.clamp(0.0, 1.0));
    }

    /// Whether the mesh has no triangles.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Adds one convex flat polygon (a fan of triangles) with a single normal.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "glTF stores f32 and meshes are far below u32 limits"
    )]
    fn push_polygon(&mut self, corners: &[DVec3], uvs: &[DVec2], transform: &DAffine3) {
        let world: Vec<DVec3> = corners
            .iter()
            .map(|corner| transform.transform_point3(*corner))
            .collect();
        let normal = (world[1] - world[0])
            .cross(world[world.len() - 1] - world[0])
            .normalize_or_zero();
        let base = u32::try_from(self.positions.len()).unwrap_or(u32::MAX - 8);
        for (corner, uv) in world.iter().zip(uvs) {
            self.positions.push(corner.as_vec3().to_array());
            self.normals.push(normal.as_vec3().to_array());
            self.uvs.push([uv.x as f32, uv.y as f32]);
            self.colors.push([self.tint[0], self.tint[1], self.tint[2], 1.0]);
        }
        for idx in 1..world.len() as u32 - 1 {
            self.indices.extend([base, base + idx, base + idx + 1]);
        }
    }

    fn push_quad(&mut self, corners: [DVec3; 4], uvs: [DVec2; 4], transform: &DAffine3) {
        self.push_polygon(&corners, &uvs, transform);
    }

    /// Adds an axis-aligned box in local space, placed by `transform`. The transform must keep handedness.
    pub fn add_box(&mut self, min: DVec3, max: DVec3, transform: &DAffine3) {
        let (a, b) = (min, max);
        let v = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
        // Each face: four corners counter-clockwise seen from outside, UVs from the face's own axes in metres.
        let faces = [
            (
                [v(b.x, a.y, a.z), v(b.x, b.y, a.z), v(b.x, b.y, b.z), v(b.x, a.y, b.z)],
                (2, 1),
            ),
            (
                [v(a.x, a.y, b.z), v(a.x, b.y, b.z), v(a.x, b.y, a.z), v(a.x, a.y, a.z)],
                (2, 1),
            ),
            (
                [v(a.x, b.y, a.z), v(a.x, b.y, b.z), v(b.x, b.y, b.z), v(b.x, b.y, a.z)],
                (0, 2),
            ),
            (
                [v(a.x, a.y, b.z), v(a.x, a.y, a.z), v(b.x, a.y, a.z), v(b.x, a.y, b.z)],
                (0, 2),
            ),
            (
                [v(a.x, a.y, b.z), v(b.x, a.y, b.z), v(b.x, b.y, b.z), v(a.x, b.y, b.z)],
                (0, 1),
            ),
            (
                [v(b.x, a.y, a.z), v(a.x, a.y, a.z), v(a.x, b.y, a.z), v(b.x, b.y, a.z)],
                (0, 1),
            ),
        ];
        for (corners, (u_axis, v_axis)) in faces {
            let uvs = corners.map(|corner| DVec2::new(corner[u_axis], corner[v_axis]));
            self.push_quad(corners, uvs, transform);
        }
    }

    /// Extrudes a polygon given in the local XY plane along local Z from `z_min` to `z_max`.
    ///
    /// The polygon may have either winding. Caps use [`procedura_geom::triangulate`].
    pub fn add_extrusion(&mut self, polygon: &[DVec2], z_min: f64, z_max: f64, transform: &DAffine3) {
        let ccw: Vec<DVec2> = if geom::signed_area(polygon) < 0.0 {
            polygon.iter().rev().copied().collect()
        } else {
            polygon.to_vec()
        };
        let count = ccw.len();
        for idx in 0..count {
            let (p, q) = (ccw[idx], ccw[(idx + 1) % count]);
            let corners = [
                DVec3::new(p.x, p.y, z_min),
                DVec3::new(q.x, q.y, z_min),
                DVec3::new(q.x, q.y, z_max),
                DVec3::new(p.x, p.y, z_max),
            ];
            let length = p.distance(q);
            let uvs = [
                DVec2::new(0.0, z_min),
                DVec2::new(length, z_min),
                DVec2::new(length, z_max),
                DVec2::new(0.0, z_max),
            ];
            self.push_quad(corners, uvs, transform);
        }
        for [a, b, c] in geom::triangulate(&ccw) {
            let front = [a, b, c].map(|idx| DVec3::new(ccw[idx].x, ccw[idx].y, z_max));
            let back = [a, c, b].map(|idx| DVec3::new(ccw[idx].x, ccw[idx].y, z_min));
            for tri in [front, back] {
                let uvs = tri.map(|point| DVec2::new(point.x, point.y));
                self.push_polygon(&tri, &uvs, transform);
            }
        }
    }

    /// Appends another mesh.
    #[expect(clippy::cast_possible_truncation, reason = "meshes are far below u32 limits")]
    pub fn append(&mut self, other: &Self) {
        let offset = self.positions.len() as u32;
        self.positions.extend(&other.positions);
        self.normals.extend(&other.normals);
        self.uvs.extend(&other.uvs);
        self.colors.extend(&other.colors);
        self.indices.extend(other.indices.iter().map(|index| index + offset));
    }

    /// Signed volume of the mesh; positive when triangles wind outward.
    pub fn signed_volume(&self) -> f64 {
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| {
                let point = |i: u32| glam::Vec3::from_array(self.positions[i as usize]).as_dvec3();
                let (a, b, c) = (point(tri[0]), point(tri[1]), point(tri[2]));
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_volume_is_positive_and_exact() {
        let mut mesh = MeshBuilder::new();
        mesh.add_box(DVec3::ZERO, DVec3::new(2.0, 3.0, 4.0), &DAffine3::IDENTITY);
        assert_eq!(mesh.triangle_count(), 12);
        assert!((mesh.signed_volume() - 24.0).abs() < 1e-5);
    }

    #[test]
    fn rotated_and_translated_box_keeps_outward_winding() {
        let transform =
            DAffine3::from_rotation_translation(glam::DQuat::from_rotation_y(0.7), DVec3::new(5.0, 1.0, -2.0));
        let mut mesh = MeshBuilder::new();
        mesh.add_box(DVec3::splat(-0.5), DVec3::splat(0.5), &transform);
        assert!((mesh.signed_volume() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn triangle_extrusion_volume_matches_prism() {
        let triangle = [DVec2::new(-2.0, 0.0), DVec2::new(2.0, 0.0), DVec2::new(0.0, 1.5)];
        for polygon in [triangle.to_vec(), triangle.iter().rev().copied().collect()] {
            let mut mesh = MeshBuilder::new();
            mesh.add_extrusion(&polygon, -0.1, 0.1, &DAffine3::IDENTITY);
            assert!(
                (mesh.signed_volume() - 3.0 * 0.2).abs() < 1e-5,
                "{}",
                mesh.signed_volume()
            );
        }
    }
}
