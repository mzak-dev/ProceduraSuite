//! 2D polygon geometry for building footprints.
//!
//! Polygons are slices of [`DVec2`] in metres, implicitly closed (edge `i` runs from point `i` to point `i + 1`,
//! wrapping around). Positive signed area means counter-clockwise winding.

mod polygon;

pub use glam::DVec2;
pub use polygon::{
    area, centroid, contains, edge_len, edge_normal, inset, is_simple, max_inset, signed_area, triangulate,
};
