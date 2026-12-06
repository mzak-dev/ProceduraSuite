//! Commands: the only way to change a document.

use crate::edit::Edit;
use crate::recipe::Value;

/// A change request. Executing one yields its inverse, which powers undo and redo.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Sets (`Some`) or removes (`None`) one recipe parameter.
    SetRecipeParam {
        /// Parameter name.
        key: String,
        /// New value, or `None` to remove the parameter.
        value: Option<Value>,
    },
    /// Changes the seed.
    SetSeed {
        /// New seed.
        seed: u32,
    },
    /// Inserts an edit at `index` in the edit layer.
    InsertEdit {
        /// Position in the edit list.
        index: usize,
        /// The edit.
        edit: Edit,
    },
    /// Removes the edit at `index`.
    RemoveEdit {
        /// Position in the edit list.
        index: usize,
    },
}

impl Command {
    /// Label shown in the undo history.
    pub fn label(&self) -> String {
        match self {
            Self::SetRecipeParam { key, .. } => format!("Parameter {key}"),
            Self::SetSeed { seed } => format!("Seed {seed}"),
            Self::InsertEdit { edit, .. } => edit.label(),
            Self::RemoveEdit { .. } => "Remove edit".to_owned(),
        }
    }
}
