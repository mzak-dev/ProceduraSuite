//! Elements of the architectural tree and their stable identifiers.

use std::collections::BTreeMap;

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::recipe::Value;

/// Stable identifier of an element.
///
/// Generated elements get a semantic path chosen by the generator (e.g. `level0/wall/front`), so they survive
/// regeneration. Elements added by the user get a permanent counter value stored in the document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ElementId {
    /// Path assigned by a generator.
    Semantic(String),
    /// Permanent id of a user-created element.
    User(u64),
}

impl ElementId {
    /// Shorthand for [`ElementId::Semantic`].
    pub fn semantic(path: impl Into<String>) -> Self {
        Self::Semantic(path.into())
    }
}

/// Kind of an architectural element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ElementKind {
    /// Root of a document.
    Building,
    /// A floor, pit or loft.
    Level,
    /// A room on a level.
    Room,
    /// A wall.
    Wall,
    /// A door, window or smoke hole cut into a wall.
    Opening,
    /// Floor or ceiling.
    Slab,
    /// A roof.
    Roof,
    /// A structural or user-added part.
    Part,
}

/// One node of the tree: semantic data only, no triangles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// Stable id.
    pub id: ElementId,
    /// What the element is.
    pub kind: ElementKind,
    /// Display name.
    pub name: String,
    /// Parent element; `None` only for the root.
    pub parent: Option<ElementId>,
    /// Parameters of this element (thickness, width, technique…).
    pub params: BTreeMap<String, Value>,
    /// Manual offset from the generated position, in metres.
    pub offset: DVec3,
    /// Hidden elements are skipped by meshing and export.
    pub hidden: bool,
}

impl Element {
    /// Creates an element with no parameters, offset zero and visible.
    pub fn new(id: ElementId, kind: ElementKind, name: impl Into<String>, parent: Option<ElementId>) -> Self {
        Self {
            id,
            kind,
            name: name.into(),
            parent,
            params: BTreeMap::new(),
            offset: DVec3::ZERO,
            hidden: false,
        }
    }
}

/// Flat, ordered store of elements; parents are referenced by id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ElementTree {
    elements: BTreeMap<ElementId, Element>,
}

impl ElementTree {
    /// Creates an empty tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces an element.
    pub fn insert(&mut self, element: Element) {
        self.elements.insert(element.id.clone(), element);
    }

    /// Looks an element up by id.
    pub fn element(&self, id: &ElementId) -> Option<&Element> {
        self.elements.get(id)
    }

    /// Mutable lookup by id.
    pub fn element_mut(&mut self, id: &ElementId) -> Option<&mut Element> {
        self.elements.get_mut(id)
    }

    /// Number of elements.
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    /// Whether the tree has no elements.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// All elements in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Element> {
        self.elements.values()
    }

    /// Direct children of `parent` in id order.
    pub fn children<'tree>(&'tree self, parent: &'tree ElementId) -> impl Iterator<Item = &'tree Element> {
        self.elements
            .values()
            .filter(move |element| element.parent.as_ref() == Some(parent))
    }
}
