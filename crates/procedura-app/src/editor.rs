//! Editor state shared by the UI and the scene.

use std::sync::Arc;

use bevy::prelude::Resource;
use procedura_arch::build_meshes;
use procedura_core::{Command, Document, Edit, ElementId, Recipe, Value};
use procedura_export::{Profile, export_glb};
use procedura_style_medieval::{HutGenerator, default_hut_recipe};

/// Message shown in the top bar.
#[derive(Debug, Clone, Default)]
pub(crate) enum Status {
    #[default]
    Idle,
    Info(String),
    Error(String),
}

/// The open building and what the user is doing with it.
#[derive(Debug, Resource)]
pub(crate) struct Editor {
    pub(crate) document: Document,
    pub(crate) selected: Option<ElementId>,
    /// The recipe the document started from, to mark modified parameters.
    pub(crate) defaults: Recipe,
    /// Set whenever the scene must be rebuilt from the document.
    pub(crate) dirty: bool,
    pub(crate) status: Status,
    pub(crate) export_path: String,
    pub(crate) save_path: String,
}

impl Editor {
    /// Opens a new log hut.
    ///
    /// # Errors
    ///
    /// Returns the generator error if the default recipe cannot be generated.
    pub(crate) fn new() -> procedura_core::Result<Self> {
        let defaults = default_hut_recipe(1);
        let document = Document::new(defaults.clone(), Arc::new(HutGenerator))?;
        Ok(Self {
            document,
            selected: None,
            defaults,
            dirty: true,
            status: Status::Idle,
            export_path: "chata.glb".to_owned(),
            save_path: "chata.procedura".to_owned(),
        })
    }

    /// Runs `command`, merging it with the previous step when it continues a drag.
    pub(crate) fn run(&mut self, command: Command) {
        match self.document.execute_coalescing(command) {
            Ok(()) => {
                self.dirty = true;
                self.status = Status::Idle;
            }
            Err(error) => self.status = Status::Error(error.to_string()),
        }
    }

    pub(crate) fn set_seed(&mut self, seed: f64) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to the field range"
        )]
        let seed = seed.clamp(0.0, 99_999.0).round() as u32;
        self.run(Command::SetSeed { seed });
    }

    pub(crate) fn randomize_seed(&mut self) {
        let seed = self.document.recipe().seed;
        self.run(Command::SetSeed {
            seed: seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) % 100_000,
        });
    }

    pub(crate) fn set_param(&mut self, key: &str, value: f64) {
        self.run(Command::SetRecipeParam {
            key: key.to_owned(),
            value: Some(Value::Float(value)),
        });
    }

    /// Moves the element so its total offset becomes `offset`, extending its existing translate edit.
    pub(crate) fn set_offset(&mut self, id: &ElementId, offset: glam::DVec3) {
        let Some(current) = self.document.tree().element(id).map(|element| element.offset) else {
            return;
        };
        let delta = offset - current;
        let existing = self
            .document
            .edits()
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, edit)| match edit {
                Edit::Translate { target, delta } if target == id => Some((index, *delta)),
                _ => None,
            });
        let command = match existing {
            Some((index, previous)) => Command::ReplaceEdit {
                index,
                edit: Edit::Translate {
                    target: id.clone(),
                    delta: previous + delta,
                },
            },
            None => Command::InsertEdit {
                index: self.document.edits().len(),
                edit: Edit::Translate {
                    target: id.clone(),
                    delta,
                },
            },
        };
        self.run(command);
    }

    pub(crate) fn set_hidden(&mut self, id: &ElementId, hidden: bool) {
        self.run(Command::InsertEdit {
            index: self.document.edits().len(),
            edit: Edit::SetHidden {
                target: id.clone(),
                hidden,
            },
        });
    }

    pub(crate) fn undo(&mut self) {
        match self.document.undo() {
            Ok(_) => self.dirty = true,
            Err(error) => self.status = Status::Error(error.to_string()),
        }
    }

    pub(crate) fn redo(&mut self) {
        match self.document.redo() {
            Ok(_) => self.dirty = true,
            Err(error) => self.status = Status::Error(error.to_string()),
        }
    }

    pub(crate) fn export(&mut self) {
        let meshes = build_meshes(self.document.tree());
        let result = export_glb(self.document.tree(), &meshes, Profile::GodotFpp)
            .map_err(|error| error.to_string())
            .and_then(|glb| std::fs::write(&self.export_path, glb).map_err(|error| error.to_string()));
        self.status = match result {
            Ok(()) => Status::Info(format!("Zapisano {}", self.export_path)),
            Err(error) => Status::Error(format!("Eksport nie powiódł się: {error}")),
        };
    }

    pub(crate) fn save(&mut self) {
        let result = self
            .document
            .to_ron()
            .map_err(|error| error.to_string())
            .and_then(|text| std::fs::write(&self.save_path, text).map_err(|error| error.to_string()));
        self.status = match result {
            Ok(()) => Status::Info(format!("Zapisano {}", self.save_path)),
            Err(error) => Status::Error(format!("Zapis nie powiódł się: {error}")),
        };
    }
}
