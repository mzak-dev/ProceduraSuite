//! Document model for ProceduraSuite.
//!
//! A [`Document`] stores a [`Recipe`] (generator parameters) and a list of [`Edit`]s (what the human changed).
//! The geometry-free [`ElementTree`] is always the result of running a [`Generator`] on the recipe and then
//! layering the edits on top, keyed by stable [`ElementId`]s. Every change goes through a [`Command`], so the UI,
//! undo/redo, MCP and scripts share one path.

mod command;
mod document;
mod edit;
mod element;
mod error;
mod generator;
mod recipe;

pub use command::Command;
pub use document::{Document, FORMAT_VERSION};
pub use edit::Edit;
pub use element::{Element, ElementId, ElementKind, ElementTree};
pub use error::{Error, Result};
pub use generator::Generator;
pub use recipe::{Recipe, Value};
