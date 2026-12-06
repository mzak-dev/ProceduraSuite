//! Parameter names shared by generators and the mesher.
//!
//! Lengths are metres. Positions use X right, Y up, Z towards the front of the building.

/// Wall start, X.
pub const X0: &str = "x0";
/// Wall start, Z.
pub const Z0: &str = "z0";
/// Wall end, X.
pub const X1: &str = "x1";
/// Wall end, Z.
pub const Z1: &str = "z1";
/// Height of a wall or box part.
pub const HEIGHT: &str = "height";
/// Thickness of a wall, slab or panel.
pub const THICKNESS: &str = "thickness";
/// Height of the lower edge above the ground (walls, openings, slabs).
pub const BASE: &str = "base";
/// Opening: distance from the wall start to the opening's centre line.
pub const ALONG: &str = "along";
/// Opening: width.
pub const WIDTH: &str = "width";
/// Opening: height above its sill.
pub const OPENING_HEIGHT: &str = "opening_height";
/// Opening: height of its sill above the wall base.
pub const SILL: &str = "sill";
/// Slab and box parts: centre X.
pub const CX: &str = "cx";
/// Slab and box parts: centre Z.
pub const CZ: &str = "cz";
/// Slab and box parts: extent along X.
pub const SIZE_X: &str = "size_x";
/// Slab and box parts: extent along Z.
pub const SIZE_Z: &str = "size_z";
/// Roof: pitch angle in degrees.
pub const PITCH: &str = "pitch";
/// Roof: eave overhang beyond the walls.
pub const OVERHANG: &str = "overhang";
/// Roof: Y of the wall tops where the roof starts.
pub const EAVE_Y: &str = "eave_y";
/// Material name, see [`crate::Material`].
pub const MATERIAL: &str = "material";
/// Door leaf: hinge side, `1.0` hinge at the opening's start, `-1.0` at its end.
pub const HINGE_SIDE: &str = "hinge_side";
/// Wall: how far the logs run past both ends (corner joints), `0` for none.
pub const PROTRUDE: &str = "protrude";
/// Wall: `1.0` shifts the log courses by half a step so crossing walls interlock.
pub const PHASE: &str = "phase";
