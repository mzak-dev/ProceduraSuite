//! Meshing of architectural elements.
//!
//! Generators describe a building as an [`procedura_core::ElementTree`] whose elements carry geometric
//! parameters (see [`keys`]). [`build_meshes`] turns that tree into one [`ElementMesh`] per element that has
//! geometry. Openings are cut by splitting walls into boxes, never by a general boolean.

mod build;
mod builder;
pub mod keys;
mod material;

pub use build::{ElementMesh, build_meshes};
pub use builder::MeshBuilder;
pub use material::Material;
