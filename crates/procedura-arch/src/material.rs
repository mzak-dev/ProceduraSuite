//! Materials of the meshes.

/// Surface material of an element mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Material {
    /// Hewn logs.
    Log,
    /// Thatch or reed roofing.
    Thatch,
    /// Packed clay: floors, hearths.
    Clay,
    /// Sawn planks: doors, shutters.
    Planks,
}

impl Material {
    /// Material for a name used in element parameters; unknown names fall back to logs.
    pub fn from_name(name: &str) -> Self {
        match name {
            "thatch" => Self::Thatch,
            "clay" => Self::Clay,
            "planks" => Self::Planks,
            _ => Self::Log,
        }
    }

    /// Stable name, also used as the glTF material name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Log => "log",
            Self::Thatch => "thatch",
            Self::Clay => "clay",
            Self::Planks => "planks",
        }
    }

    /// Base colour as linear RGBA, until textures arrive.
    pub fn base_color(self) -> [f32; 4] {
        match self {
            Self::Log => [0.30, 0.18, 0.09, 1.0],
            Self::Thatch => [0.55, 0.42, 0.18, 1.0],
            Self::Clay => [0.36, 0.25, 0.16, 1.0],
            Self::Planks => [0.42, 0.28, 0.14, 1.0],
        }
    }
}
