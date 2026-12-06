//! The document: recipe + edit layer + generated tree, with undo and RON persistence.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::edit::Edit;
use crate::element::{ElementId, ElementTree};
use crate::error::{Error, Result};
use crate::generator::Generator;
use crate::recipe::Recipe;

/// Highest `.procedura` file format version this build reads and the one it writes.
pub const FORMAT_VERSION: u32 = 1;

/// The persistent part of a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct DocumentFile {
    version: u32,
    recipe: Recipe,
    edits: Vec<Edit>,
}

#[derive(Debug)]
struct HistoryEntry {
    label: String,
    undo: Command,
    redo: Command,
}

/// A building under edit.
#[derive(Debug)]
pub struct Document {
    file: DocumentFile,
    generator: Arc<dyn Generator>,
    tree: ElementTree,
    orphaned: Vec<usize>,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
}

impl Document {
    /// Creates a document and generates its first tree.
    ///
    /// # Errors
    ///
    /// Returns the generator's error if the recipe cannot be generated.
    pub fn new(recipe: Recipe, generator: Arc<dyn Generator>) -> Result<Self> {
        Self::with_file(
            DocumentFile {
                version: FORMAT_VERSION,
                recipe,
                edits: Vec::new(),
            },
            generator,
        )
    }

    fn with_file(file: DocumentFile, generator: Arc<dyn Generator>) -> Result<Self> {
        let mut document = Self {
            file,
            generator,
            tree: ElementTree::new(),
            orphaned: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };
        document.regenerate()?;
        Ok(document)
    }

    /// The recipe.
    pub fn recipe(&self) -> &Recipe {
        &self.file.recipe
    }

    /// The edit layer, oldest first.
    pub fn edits(&self) -> &[Edit] {
        &self.file.edits
    }

    /// The generated tree with all edits applied.
    pub fn tree(&self) -> &ElementTree {
        &self.tree
    }

    /// Indices of edits whose target no longer exists after the last regeneration.
    pub fn orphaned_edits(&self) -> &[usize] {
        &self.orphaned
    }

    /// Label of the command that [`Document::undo`] would revert.
    pub fn undo_label(&self) -> Option<&str> {
        self.undo_stack.last().map(|entry| entry.label.as_str())
    }

    /// Label of the command that [`Document::redo`] would reapply.
    pub fn redo_label(&self) -> Option<&str> {
        self.redo_stack.last().map(|entry| entry.label.as_str())
    }

    /// Runs a command, regenerates, and records it for undo. Clears the redo stack.
    ///
    /// # Errors
    ///
    /// Fails when the command is invalid or regeneration fails; the document is left unchanged in that case.
    pub fn execute(&mut self, command: Command) -> Result<()> {
        let label = command.label();
        let inverse = self.apply(&command)?;
        self.redo_stack.clear();
        self.undo_stack.push(HistoryEntry {
            label,
            undo: inverse,
            redo: command,
        });
        Ok(())
    }

    /// Like [`Document::execute`], but merges into the previous undo step when both commands share a
    /// [`Command::coalesce_key`] and nothing was undone in between.
    ///
    /// # Errors
    ///
    /// See [`Document::execute`].
    pub fn execute_coalescing(&mut self, command: Command) -> Result<()> {
        let key = command.coalesce_key();
        let mergeable = key.is_some()
            && self.redo_stack.is_empty()
            && self
                .undo_stack
                .last()
                .is_some_and(|entry| entry.redo.coalesce_key() == key);
        if !mergeable {
            return self.execute(command);
        }
        let label = command.label();
        // The merged step keeps the original inverse, so one undo returns to the state before the drag began.
        self.apply(&command)?;
        if let Some(entry) = self.undo_stack.last_mut() {
            entry.redo = command;
            entry.label = label;
        }
        Ok(())
    }

    /// Convenience: appends an edit at the end of the edit layer.
    ///
    /// # Errors
    ///
    /// See [`Document::execute`].
    pub fn add_edit(&mut self, edit: Edit) -> Result<()> {
        self.execute(Command::InsertEdit {
            index: self.file.edits.len(),
            edit,
        })
    }

    /// Reverts the last command. Returns `false` when there is nothing to undo.
    ///
    /// # Errors
    ///
    /// Fails if regeneration fails; the entry stays on the undo stack.
    pub fn undo(&mut self) -> Result<bool> {
        let Some(entry) = self.undo_stack.pop() else {
            return Ok(false);
        };
        if let Err(error) = self.apply(&entry.undo) {
            self.undo_stack.push(entry);
            return Err(error);
        }
        self.redo_stack.push(entry);
        Ok(true)
    }

    /// Reapplies the last undone command. Returns `false` when there is nothing to redo.
    ///
    /// # Errors
    ///
    /// Fails if regeneration fails; the entry stays on the redo stack.
    pub fn redo(&mut self) -> Result<bool> {
        let Some(entry) = self.redo_stack.pop() else {
            return Ok(false);
        };
        if let Err(error) = self.apply(&entry.redo) {
            self.redo_stack.push(entry);
            return Err(error);
        }
        self.undo_stack.push(entry);
        Ok(true)
    }

    /// Applies a command without touching history and returns its inverse. Rolls back on failure.
    fn apply(&mut self, command: &Command) -> Result<Command> {
        let backup = self.file.clone();
        let outcome = self
            .mutate(command)
            .and_then(|inverse| self.regenerate().map(|()| inverse));
        if outcome.is_err() {
            self.file = backup;
            if let Err(error) = self.regenerate() {
                tracing::error!(%error, "regeneration failed while rolling back a command");
            }
        }
        outcome
    }

    fn mutate(&mut self, command: &Command) -> Result<Command> {
        match command {
            Command::SetRecipeParam { key, value } => {
                let previous = match value {
                    Some(value) => self.file.recipe.params.insert(key.clone(), value.clone()),
                    None => self.file.recipe.params.remove(key),
                };
                Ok(Command::SetRecipeParam {
                    key: key.clone(),
                    value: previous,
                })
            }
            Command::SetSeed { seed } => {
                let previous = std::mem::replace(&mut self.file.recipe.seed, *seed);
                Ok(Command::SetSeed { seed: previous })
            }
            Command::InsertEdit { index, edit } => {
                let len = self.file.edits.len();
                if *index > len {
                    return Err(Error::EditIndex { index: *index, len });
                }
                self.file.edits.insert(*index, edit.clone());
                Ok(Command::RemoveEdit { index: *index })
            }
            Command::ReplaceEdit { index, edit } => {
                let len = self.file.edits.len();
                let Some(slot) = self.file.edits.get_mut(*index) else {
                    return Err(Error::EditIndex { index: *index, len });
                };
                let previous = std::mem::replace(slot, edit.clone());
                Ok(Command::ReplaceEdit {
                    index: *index,
                    edit: previous,
                })
            }
            Command::RemoveEdit { index } => {
                let len = self.file.edits.len();
                if *index >= len {
                    return Err(Error::EditIndex { index: *index, len });
                }
                let edit = self.file.edits.remove(*index);
                Ok(Command::InsertEdit { index: *index, edit })
            }
        }
    }

    /// Reruns the generator and layers the edits on the result. Edits whose target is gone become orphaned.
    ///
    /// # Errors
    ///
    /// Returns the generator's error; the previous tree is kept.
    pub fn regenerate(&mut self) -> Result<()> {
        let mut tree = self.generator.generate(&self.file.recipe)?;
        let mut orphaned = Vec::new();
        for (index, edit) in self.file.edits.iter().enumerate() {
            match tree.element_mut(edit.target()) {
                Some(element) => edit.apply(element),
                None => orphaned.push(index),
            }
        }
        if !orphaned.is_empty() {
            tracing::warn!(count = orphaned.len(), "edits lost their target element");
        }
        self.tree = tree;
        self.orphaned = orphaned;
        Ok(())
    }

    /// Whether `id` exists in the current tree.
    pub fn contains(&self, id: &ElementId) -> bool {
        self.tree.element(id).is_some()
    }

    /// Serializes the document (recipe and edits) to RON.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Serialize`] if encoding fails.
    pub fn to_ron(&self) -> Result<String> {
        ron::ser::to_string_pretty(&self.file, ron::ser::PrettyConfig::default()).map_err(Error::Serialize)
    }

    /// Loads a document from RON, migrating older versions, and regenerates it with `generator`.
    ///
    /// # Errors
    ///
    /// Fails on malformed text, a newer format version, or a generation error.
    pub fn from_ron(text: &str, generator: Arc<dyn Generator>) -> Result<Self> {
        let mut file: DocumentFile = ron::from_str(text).map_err(Error::Parse)?;
        if file.version > FORMAT_VERSION {
            return Err(Error::UnsupportedVersion {
                found: file.version,
                supported: FORMAT_VERSION,
            });
        }
        // Migrations from older versions are added here, one step per version.
        file.version = FORMAT_VERSION;
        Self::with_file(file, generator)
    }
}
