//! Manual overrides pinned to element ids.

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::element::{Element, ElementId};
use crate::recipe::Value;

/// One manual change. It targets an id, not triangles, so it survives regeneration while the element exists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    /// Overrides one parameter of the element.
    SetParam {
        /// Element to change.
        target: ElementId,
        /// Parameter name.
        key: String,
        /// New value.
        value: Value,
    },
    /// Moves the element by `delta` metres relative to where the generator put it.
    Translate {
        /// Element to move.
        target: ElementId,
        /// Offset added to the element's offset.
        delta: DVec3,
    },
    /// Shows or hides the element.
    SetHidden {
        /// Element to change.
        target: ElementId,
        /// Whether the element becomes hidden.
        hidden: bool,
    },
}

impl Edit {
    /// The element this edit is pinned to.
    pub fn target(&self) -> &ElementId {
        match self {
            Self::SetParam { target, .. } | Self::Translate { target, .. } | Self::SetHidden { target, .. } => target,
        }
    }

    /// Human-readable label for the undo history.
    pub fn label(&self) -> String {
        match self {
            Self::SetParam { key, .. } => format!("Set {key}"),
            Self::Translate { .. } => "Move element".to_owned(),
            Self::SetHidden { hidden: true, .. } => "Hide element".to_owned(),
            Self::SetHidden { hidden: false, .. } => "Show element".to_owned(),
        }
    }

    pub(crate) fn apply(&self, element: &mut Element) {
        match self {
            Self::SetParam { key, value, .. } => {
                element.params.insert(key.clone(), value.clone());
            }
            Self::Translate { delta, .. } => element.offset += *delta,
            Self::SetHidden { hidden, .. } => element.hidden = *hidden,
        }
    }
}
