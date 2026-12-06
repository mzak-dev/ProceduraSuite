//! The generator boundary between style packs and the document.

use crate::element::ElementTree;
use crate::error::Result;
use crate::recipe::Recipe;

/// Turns a recipe into an element tree. Style packs implement this; the document only sees the trait.
///
/// Implementations must be deterministic for a given recipe and must give generated elements semantic ids.
pub trait Generator: std::fmt::Debug + Send + Sync {
    /// Generates the tree for `recipe`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Generation`] when the recipe cannot be turned into a valid building.
    fn generate(&self, recipe: &Recipe) -> Result<ElementTree>;
}

const _: Option<&dyn Generator> = None;
