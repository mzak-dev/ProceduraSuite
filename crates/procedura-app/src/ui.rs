//! egui panels: top bar, parameters, outliner and properties.

use bevy::ecs::error::Result as BevyResult;
use bevy::prelude::ResMut;
use bevy_egui::{EguiContexts, egui};
use glam::DVec3;
use procedura_core::{Command, Element, ElementId, ElementTree, Value};

use crate::editor::{Editor, Status};

/// Label, range and unit of each hut parameter, in display order.
const PARAMETERS: &[(&str, &str, f64, f64, &str)] = &[
    ("width", "Szerokość", 3.5, 12.0, " m"),
    ("depth", "Głębokość", 3.0, 9.0, " m"),
    ("wall_height", "Wysokość ścian", 1.6, 3.2, " m"),
    ("wall_thickness", "Średnica bali", 0.15, 0.4, " m"),
    ("plinth_height", "Podmurówka", 0.1, 0.5, " m"),
    ("vestibule_width", "Szerokość sieni", 1.6, 4.0, " m"),
    ("door_width", "Szerokość drzwi", 0.7, 1.3, " m"),
    ("door_height", "Wysokość drzwi", 1.5, 2.2, " m"),
    ("window_width", "Szerokość okienka", 0.3, 1.0, " m"),
    ("window_height", "Wysokość okienka", 0.25, 0.8, " m"),
    ("window_sill", "Parapet", 0.8, 1.5, " m"),
    ("roof_pitch", "Kąt dachu", 20.0, 60.0, "°"),
    ("roof_overhang", "Okap", 0.1, 0.9, " m"),
];

pub(crate) fn editor_ui(mut contexts: EguiContexts<'_, '_>, mut editor: ResMut<'_, Editor>) -> BevyResult {
    let ctx = contexts.ctx_mut()?.clone();
    shortcuts(&ctx, &mut editor);
    let mut viewport_ui = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    egui::Panel::top("top_bar").show(&mut viewport_ui, |ui| top_bar(ui, &mut editor));
    egui::Panel::left("parameters")
        .default_size(260.0)
        .show(&mut viewport_ui, |ui| parameters(ui, &mut editor));
    egui::Panel::right("outliner")
        .default_size(280.0)
        .show(&mut viewport_ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Elementy");
                outliner(ui, &mut editor);
                ui.separator();
                properties(ui, &mut editor);
            });
        });
    Ok(())
}

fn shortcuts(ctx: &egui::Context, editor: &mut Editor) {
    let (undo, redo) = ctx.input(|input| {
        let command = input.modifiers.command;
        let redo =
            command && (input.key_pressed(egui::Key::Y) || (input.modifiers.shift && input.key_pressed(egui::Key::Z)));
        (
            command && !input.modifiers.shift && input.key_pressed(egui::Key::Z),
            redo,
        )
    });
    if undo {
        editor.undo();
    } else if redo {
        editor.redo();
    }
}

fn top_bar(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        ui.strong("ProceduraSuite");
        ui.separator();
        let undo_label = editor.document.undo_label().map(str::to_owned);
        if ui
            .add_enabled(undo_label.is_some(), egui::Button::new("↶ Cofnij"))
            .on_hover_text(undo_label.unwrap_or_default())
            .clicked()
        {
            editor.undo();
        }
        let redo_label = editor.document.redo_label().map(str::to_owned);
        if ui
            .add_enabled(redo_label.is_some(), egui::Button::new("↷ Ponów"))
            .on_hover_text(redo_label.unwrap_or_default())
            .clicked()
        {
            editor.redo();
        }
        ui.separator();
        if ui.button("Zapisz .procedura").clicked() {
            editor.save();
        }
        if ui.button("Eksportuj .glb").clicked() {
            editor.export();
        }
        ui.separator();
        match &editor.status {
            Status::Idle => {}
            Status::Info(text) => {
                ui.colored_label(egui::Color32::LIGHT_GREEN, text);
            }
            Status::Error(text) => {
                ui.colored_label(egui::Color32::LIGHT_RED, text);
            }
        }
    });
}

fn parameters(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.heading("Chata zrębowa z sienią");
    ui.separator();
    let mut seed = editor.document.recipe().seed;
    ui.horizontal(|ui| {
        ui.label("Ziarno");
        if ui.add(egui::DragValue::new(&mut seed)).changed() {
            editor.run(Command::SetSeed { seed });
        }
        if ui.button("Losuj").clicked() {
            editor.run(Command::SetSeed {
                seed: seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) % 100_000,
            });
        }
    });
    ui.add_space(6.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        for &(key, label, min, max, suffix) in PARAMETERS {
            let Some(mut value) = editor.document.recipe().float(key) else {
                continue;
            };
            ui.label(label);
            if ui
                .add(egui::Slider::new(&mut value, min..=max).suffix(suffix))
                .changed()
            {
                editor.set_param(key, value);
            }
        }
    });
}

fn outliner(ui: &mut egui::Ui, editor: &mut Editor) {
    let roots: Vec<ElementId> = editor
        .document
        .tree()
        .iter()
        .filter(|element| element.parent.is_none())
        .map(|element| element.id.clone())
        .collect();
    for root in roots {
        outline_node(ui, editor, &root, 0);
    }
}

fn children_of(tree: &ElementTree, id: &ElementId) -> Vec<ElementId> {
    tree.children(id).map(|element| element.id.clone()).collect()
}

fn outline_node(ui: &mut egui::Ui, editor: &mut Editor, id: &ElementId, depth: usize) {
    let tree = editor.document.tree();
    let Some(element) = tree.element(id) else { return };
    let name = if element.hidden {
        format!("{} (ukryty)", element.name)
    } else {
        element.name.clone()
    };
    let children = children_of(tree, id);
    let selected = editor.selected.as_ref() == Some(id);
    let clicked = if children.is_empty() {
        ui.selectable_label(selected, name).clicked()
    } else {
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(id),
            depth < 2,
        );
        let mut clicked = false;
        state
            .show_header(ui, |ui| clicked = ui.selectable_label(selected, name).clicked())
            .body(|ui| {
                for child in &children {
                    outline_node(ui, editor, child, depth + 1);
                }
            });
        clicked
    };
    if clicked {
        editor.selected = Some(id.clone());
        editor.dirty = true;
    }
}

fn properties(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.heading("Właściwości");
    let Some(id) = editor.selected.clone() else {
        ui.label("Zaznacz element na liście.");
        return;
    };
    let Some(element) = editor.document.tree().element(&id).cloned() else {
        ui.label("Zaznaczony element zniknął po regeneracji.");
        return;
    };
    element_header(ui, &element);
    let mut offset = element.offset;
    let mut moved = false;
    ui.horizontal(|ui| {
        ui.label("Przesunięcie");
        for (axis, value) in [("x", &mut offset.x), ("y", &mut offset.y), ("z", &mut offset.z)] {
            moved |= ui
                .add(egui::DragValue::new(value).speed(0.01).prefix(axis).suffix(" m"))
                .changed();
        }
    });
    if moved {
        editor.set_offset(&id, DVec3::new(offset.x, offset.y, offset.z));
    }
    let mut hidden = element.hidden;
    if ui.checkbox(&mut hidden, "Ukryty").changed() {
        editor.set_hidden(&id, hidden);
    }
    if !editor.document.orphaned_edits().is_empty() {
        ui.colored_label(
            egui::Color32::YELLOW,
            format!("Osierocone edycje: {}", editor.document.orphaned_edits().len()),
        );
    }
    ui.add_space(4.0);
    egui::CollapsingHeader::new("Parametry")
        .default_open(true)
        .show(ui, |ui| {
            for (key, value) in &element.params {
                let text = match value {
                    Value::Float(value) => format!("{value:.3}"),
                    Value::Int(value) => value.to_string(),
                    Value::Bool(value) => value.to_string(),
                    Value::Text(value) => value.clone(),
                };
                ui.horizontal(|ui| {
                    ui.weak(key);
                    ui.label(text);
                });
            }
        });
}

fn element_header(ui: &mut egui::Ui, element: &Element) {
    ui.strong(&element.name);
    ui.weak(format!("{:?}  ·  {:?}", element.kind, element.id));
}
