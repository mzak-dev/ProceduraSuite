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
    /// Replaces the edit at `index`, e.g. while dragging a gizmo.
    ReplaceEdit {
        /// Position in the edit list.
        index: usize,
        /// The new edit.
        edit: Edit,
    },
}

impl Command {
    /// Label shown in the undo history.
    pub fn label(&self) -> String {
        match self {
            Self::SetRecipeParam { key, .. } => format!("Parameter {key}"),
            Self::SetSeed { seed } => format!("Seed {seed}"),
            Self::InsertEdit { edit, .. } | Self::ReplaceEdit { edit, .. } => edit.label(),
            Self::RemoveEdit { .. } => "Remove edit".to_owned(),
        }
    }

    /// Commands with the same key merge into one undo step when run through
    /// [`crate::Document::execute_coalescing`], so dragging a slider is a single step.
    pub fn coalesce_key(&self) -> Option<String> {
        match self {
            Self::SetRecipeParam { key, .. } => Some(format!("param:{key}")),
            Self::ReplaceEdit { index, .. } => Some(format!("edit:{index}")),
            Self::SetSeed { .. } | Self::InsertEdit { .. } | Self::RemoveEdit { .. } => None,
        }
    }
}
