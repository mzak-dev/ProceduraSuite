//! M1 acceptance: apply edits, regenerate with another parameter, edits survive.

use std::sync::Arc;

use glam::DVec3;
use procedura_core::{
    Command, Document, Edit, Element, ElementId, ElementKind, ElementTree, Error, Generator, Recipe, Result, Value,
};

/// Test generator: one building with `levels` levels and a front wall and `windows` windows per level.
#[derive(Debug)]
struct BoxGenerator;

impl Generator for BoxGenerator {
    fn generate(&self, recipe: &Recipe) -> Result<ElementTree> {
        let levels = recipe.int("levels").unwrap_or(1);
        let height = recipe.float("wall_height").unwrap_or(2.4);
        let windows = recipe.int("windows").unwrap_or(1);
        if levels < 1 {
            return Err(Error::Generation("levels must be at least 1".to_owned()));
        }
        let root = ElementId::semantic("building");
        let mut tree = ElementTree::new();
        tree.insert(Element::new(root.clone(), ElementKind::Building, "Building", None));
        for level in 0..levels {
            let wall_id = ElementId::semantic(format!("level{level}/wall/front"));
            let mut wall = Element::new(wall_id.clone(), ElementKind::Wall, "Front wall", Some(root.clone()));
            wall.params.insert("height".to_owned(), Value::Float(height));
            tree.insert(wall);
            for window in 0..windows {
                let id = ElementId::semantic(format!("level{level}/wall/front/window{window}"));
                tree.insert(Element::new(id, ElementKind::Opening, "Window", Some(wall_id.clone())));
            }
        }
        Ok(tree)
    }
}

fn recipe() -> Recipe {
    let mut recipe = Recipe::new("test", 7);
    recipe.params.insert("levels".to_owned(), Value::Int(2));
    recipe
}

fn window(level: u32, index: u32) -> ElementId {
    ElementId::semantic(format!("level{level}/wall/front/window{index}"))
}

#[test]
fn edits_survive_regeneration_with_a_changed_parameter() {
    let mut document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    let wall = ElementId::semantic("level0/wall/front");

    document
        .add_edit(Edit::Translate {
            target: window(0, 0),
            delta: DVec3::new(0.3, 0.0, 0.0),
        })
        .expect("move window");
    document
        .add_edit(Edit::SetParam {
            target: wall.clone(),
            key: "thickness".to_owned(),
            value: Value::Float(0.3),
        })
        .expect("thicken wall");
    document
        .add_edit(Edit::SetHidden {
            target: window(1, 0),
            hidden: true,
        })
        .expect("hide window");

    document
        .execute(Command::SetRecipeParam {
            key: "wall_height".to_owned(),
            value: Some(Value::Float(3.0)),
        })
        .expect("change wall height");

    let tree = document.tree();
    assert_eq!(
        tree.element(&wall).and_then(|e| e.params.get("height")),
        Some(&Value::Float(3.0))
    );
    assert_eq!(
        tree.element(&wall).and_then(|e| e.params.get("thickness")),
        Some(&Value::Float(0.3))
    );
    assert_eq!(
        tree.element(&window(0, 0)).map(|e| e.offset),
        Some(DVec3::new(0.3, 0.0, 0.0))
    );
    assert_eq!(tree.element(&window(1, 0)).map(|e| e.hidden), Some(true));
    assert_eq!(document.orphaned_edits(), []);
}

#[test]
fn edits_on_removed_elements_are_orphaned_and_return_after_undo() {
    let mut document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    document
        .add_edit(Edit::SetHidden {
            target: window(1, 0),
            hidden: true,
        })
        .expect("hide window");

    document
        .execute(Command::SetRecipeParam {
            key: "levels".to_owned(),
            value: Some(Value::Int(1)),
        })
        .expect("drop to one level");
    assert_eq!(document.orphaned_edits(), &[0]);
    assert!(!document.contains(&window(1, 0)));

    assert!(document.undo().expect("undo"));
    assert_eq!(document.orphaned_edits(), []);
    assert_eq!(document.tree().element(&window(1, 0)).map(|e| e.hidden), Some(true));
}

#[test]
fn undo_and_redo_walk_the_history() {
    let mut document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    document
        .add_edit(Edit::Translate {
            target: window(0, 0),
            delta: DVec3::X,
        })
        .expect("move");
    document.execute(Command::SetSeed { seed: 9 }).expect("seed");
    assert_eq!(document.undo_label(), Some("Seed 9"));

    assert!(document.undo().expect("undo seed"));
    assert_eq!(document.recipe().seed, 7);
    assert!(document.undo().expect("undo move"));
    assert_eq!(document.edits(), []);
    assert!(!document.undo().expect("nothing left"));

    assert!(document.redo().expect("redo move"));
    assert!(document.redo().expect("redo seed"));
    assert_eq!(document.recipe().seed, 9);
    assert_eq!(document.edits().len(), 1);
}

#[test]
fn failed_command_leaves_the_document_unchanged() {
    let mut document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    let before = document.tree().clone();
    let result = document.execute(Command::SetRecipeParam {
        key: "levels".to_owned(),
        value: Some(Value::Int(0)),
    });
    assert!(matches!(result, Err(Error::Generation(_))));
    assert_eq!(document.recipe().int("levels"), Some(2));
    assert_eq!(document.tree(), &before);
    assert!(document.undo_label().is_none());
}

#[test]
fn ron_round_trip_keeps_recipe_and_edits() {
    let mut document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    document
        .add_edit(Edit::Translate {
            target: window(0, 0),
            delta: DVec3::new(0.3, 0.0, 0.0),
        })
        .expect("move");

    let text = document.to_ron().expect("serialize");
    let loaded = Document::from_ron(&text, Arc::new(BoxGenerator)).expect("load");
    assert_eq!(loaded.recipe(), document.recipe());
    assert_eq!(loaded.edits(), document.edits());
    assert_eq!(loaded.tree(), document.tree());
}

#[test]
fn newer_format_versions_are_rejected() {
    let document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    let text = document
        .to_ron()
        .expect("serialize")
        .replacen("version: 1", "version: 99", 1);
    let result = Document::from_ron(&text, Arc::new(BoxGenerator));
    assert!(matches!(result, Err(Error::UnsupportedVersion { found: 99, .. })));
}

#[test]
fn coalescing_merges_a_drag_into_one_undo_step() {
    let mut document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    for height in [2.5, 2.8, 3.1] {
        document
            .execute_coalescing(Command::SetRecipeParam {
                key: "wall_height".to_owned(),
                value: Some(Value::Float(height)),
            })
            .expect("drag");
    }
    assert_eq!(document.recipe().float("wall_height"), Some(3.1));
    assert!(document.undo().expect("undo"));
    assert_eq!(
        document.recipe().float("wall_height"),
        None,
        "one undo reverts the whole drag"
    );
    assert!(!document.undo().expect("nothing left"));
    assert!(document.redo().expect("redo"));
    assert_eq!(document.recipe().float("wall_height"), Some(3.1));
}

#[test]
fn replace_edit_swaps_in_place_and_inverts() {
    let mut document = Document::new(recipe(), Arc::new(BoxGenerator)).expect("generate");
    document
        .add_edit(Edit::Translate {
            target: window(0, 0),
            delta: DVec3::X,
        })
        .expect("move");
    document
        .execute(Command::ReplaceEdit {
            index: 0,
            edit: Edit::Translate {
                target: window(0, 0),
                delta: DVec3::Z,
            },
        })
        .expect("replace");
    assert_eq!(document.tree().element(&window(0, 0)).map(|e| e.offset), Some(DVec3::Z));
    assert!(document.undo().expect("undo"));
    assert_eq!(document.tree().element(&window(0, 0)).map(|e| e.offset), Some(DVec3::X));
}
