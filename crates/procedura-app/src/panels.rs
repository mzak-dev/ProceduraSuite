//! Floating panels over the viewport: the element browser and the inspector.

use bevy_egui::egui::{self, Align2, Frame, Margin, RichText, Sense, Vec2};
use glam::DVec3;
use procedura_core::{Command, Element, ElementId, ElementKind, ElementTree};

use crate::editor::Editor;
use crate::theme::{self, ACCENT, DIM, FAINT, TEXT, WARN, ic};
use crate::view::{Stage, View};

/// One adjustable recipe parameter.
struct Param {
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
    unit: &'static str,
    stage: Stage,
}

const fn metres(key: &'static str, label: &'static str, hint: &'static str, min: f64, max: f64, stage: Stage) -> Param {
    Param {
        key,
        label,
        hint,
        min,
        max,
        step: 0.05,
        decimals: 2,
        unit: "m",
        stage,
    }
}

const PARAMS: &[Param] = &[
    metres(
        "width",
        "Szerokość",
        "Wymiar wzdłuż kalenicy.",
        3.5,
        12.0,
        Stage::Outline,
    ),
    metres(
        "depth",
        "Głębokość",
        "Wymiar w poprzek kalenicy.",
        3.0,
        9.0,
        Stage::Outline,
    ),
    metres(
        "vestibule_width",
        "Szerokość sieni",
        "Sień dzieli chatę na dwie izby.",
        1.6,
        4.0,
        Stage::Outline,
    ),
    metres(
        "wall_height",
        "Wysokość ścian",
        "Od podmurówki do oczepu.",
        1.6,
        3.2,
        Stage::Walls,
    ),
    metres(
        "wall_thickness",
        "Średnica bali",
        "Grubość zrębu; wpływa na wysokość wieńca.",
        0.15,
        0.4,
        Stage::Walls,
    ),
    metres(
        "plinth_height",
        "Podmurówka",
        "Kamienny cokół pod zrębem.",
        0.1,
        0.5,
        Stage::Walls,
    ),
    metres("door_width", "Szerokość drzwi", "", 0.7, 1.3, Stage::Openings),
    metres("door_height", "Wysokość drzwi", "", 1.5, 2.2, Stage::Openings),
    metres("window_width", "Szerokość okienka", "", 0.3, 1.0, Stage::Openings),
    metres("window_height", "Wysokość okienka", "", 0.25, 0.8, Stage::Openings),
    metres(
        "window_sill",
        "Parapet",
        "Wysokość dolnej krawędzi okienka.",
        0.8,
        1.5,
        Stage::Openings,
    ),
    Param {
        key: "roof_pitch",
        label: "Kąt dachu",
        hint: "Nachylenie połaci.",
        min: 20.0,
        max: 60.0,
        step: 1.0,
        decimals: 0,
        unit: "°",
        stage: Stage::Roof,
    },
    metres(
        "roof_overhang",
        "Okap",
        "Wysięg dachu poza ściany.",
        0.1,
        0.9,
        Stage::Roof,
    ),
];

/// Polish name of an element kind.
fn kind_label(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Building => "budynek",
        ElementKind::Level => "kondygnacja",
        ElementKind::Room => "izba",
        ElementKind::Wall => "ściana",
        ElementKind::Opening => "otwór",
        ElementKind::Slab => "podłoga",
        ElementKind::Roof => "dach",
        ElementKind::Part => "część",
        _ => "element",
    }
}

fn kind_icon(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Building => ic::HOUSE,
        ElementKind::Wall => ic::WALL,
        ElementKind::Opening => ic::DOOR,
        ElementKind::Roof => ic::HOUSE_LINE,
        ElementKind::Slab => ic::SQUARE,
        _ => ic::CUBE,
    }
}

struct Row {
    id: ElementId,
    depth: usize,
    has_children: bool,
}

fn collect_rows(tree: &ElementTree, view: &View, id: &ElementId, depth: usize, rows: &mut Vec<Row>) {
    let children: Vec<&Element> = tree.children(id).collect();
    rows.push(Row {
        id: id.clone(),
        depth,
        has_children: !children.is_empty(),
    });
    if view.collapsed.contains(id) {
        return;
    }
    for child in children {
        collect_rows(tree, view, &child.id, depth + 1, rows);
    }
}

#[expect(clippy::fn_params_excessive_bools, reason = "visual state flags of one row")]
/// A browser row: caret, eye, name and a mono kind label.
fn tree_row(
    ui: &mut egui::Ui,
    depth: usize,
    caret: Option<bool>,
    visible: bool,
    label: &str,
    value: &str,
    selected: bool,
) -> (egui::Response, bool, bool) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 0, theme::ACTIVE);
    } else if response.hovered() {
        painter.rect_filled(rect, 0, theme::HOVER);
    }
    let caret_x = rect.left() + 12.0 + depth as f32 * 16.0;
    let centre_y = rect.center().y;
    if let Some(open) = caret {
        painter.text(
            egui::pos2(caret_x, centre_y),
            Align2::LEFT_CENTER,
            if open { ic::CARET_DOWN } else { ic::CARET_RIGHT },
            egui::FontId::proportional(9.0),
            DIM,
        );
    }
    let eye_x = caret_x + 14.0;
    let eye_rect = egui::Rect::from_min_size(egui::pos2(eye_x, rect.top()), Vec2::new(18.0, rect.height()));
    let caret_rect = egui::Rect::from_min_size(egui::pos2(caret_x - 4.0, rect.top()), Vec2::new(16.0, rect.height()));
    let click = response.clicked().then(|| response.interact_pointer_pos()).flatten();
    let eye_hit = click.is_some_and(|pos| eye_rect.contains(pos));
    let caret_hit = caret.is_some() && click.is_some_and(|pos| caret_rect.contains(pos));
    painter.text(
        egui::pos2(eye_x, centre_y),
        Align2::LEFT_CENTER,
        if visible { ic::EYE } else { ic::EYE_SLASH },
        egui::FontId::proportional(14.0),
        if visible { DIM } else { FAINT },
    );
    painter.text(
        egui::pos2(eye_x + 22.0, centre_y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.5),
        if visible { TEXT } else { FAINT },
    );
    painter.text(
        rect.right_center() - Vec2::new(14.0, 0.0),
        Align2::RIGHT_CENTER,
        value,
        theme::mono(11.5),
        DIM,
    );
    (response, eye_hit, caret_hit)
}

/// The element browser (left): the generated tree with visibility toggles.
pub(crate) fn browser(ui: &mut egui::Ui, editor: &mut Editor, view: &mut View, height: f32) {
    ui.set_height(height);
    theme::panel_header(ui, None, "Przeglądarka", |ui| {
        let count = editor.document.tree().iter().count();
        ui.label(RichText::new(format!("{count}")).font(theme::mono(12.0)).color(DIM));
    });
    let mut rows = Vec::new();
    let roots: Vec<ElementId> = editor
        .document
        .tree()
        .iter()
        .filter(|element| element.parent.is_none())
        .map(|element| element.id.clone())
        .collect();
    for root in &roots {
        collect_rows(editor.document.tree(), view, root, 0, &mut rows);
    }
    let mut select = None;
    let mut toggle_hidden = None;
    egui::ScrollArea::vertical()
        .max_height(height - 40.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows {
                let Some(element) = editor.document.tree().element(&row.id) else {
                    continue;
                };
                let caret = row.has_children.then(|| !view.collapsed.contains(&row.id));
                let selected = editor.selected.as_ref() == Some(&row.id);
                let (response, eye_hit, caret_hit) = tree_row(
                    ui,
                    row.depth,
                    caret,
                    !element.hidden,
                    &element.name,
                    kind_label(element.kind),
                    selected,
                );
                if eye_hit {
                    toggle_hidden = Some((row.id.clone(), !element.hidden));
                } else if caret_hit {
                    if !view.collapsed.remove(&row.id) {
                        view.collapsed.insert(row.id.clone());
                    }
                } else if response.clicked() {
                    select = Some(row.id.clone());
                }
            }
        });
    if let Some((id, hidden)) = toggle_hidden {
        editor.set_hidden(&id, hidden);
    }
    if let Some(id) = select {
        editor.selected = Some(id);
        editor.dirty = true;
    }
}

fn param_row(ui: &mut egui::Ui, editor: &mut Editor, param: &Param) {
    let Some(mut value) = editor.document.recipe().float(param.key) else {
        return;
    };
    let default = editor.defaults.float(param.key);
    let modified = default.is_some_and(|default| (default - value).abs() > 1e-9);
    let hint = (!param.hint.is_empty()).then_some(param.hint);
    let changed = theme::prop_row(ui, param.label, modified, hint, |ui| {
        theme::num_field(
            ui,
            &mut value,
            param.min..=param.max,
            param.step,
            param.decimals,
            param.unit,
            modified,
        )
        .changed()
    });
    if changed {
        editor.set_param(param.key, value);
    }
}

fn seed_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut seed = f64::from(editor.document.recipe().seed);
    let default = f64::from(editor.defaults.seed);
    let modified = (seed - default).abs() > 0.5;
    let (changed, dice) = theme::prop_row(
        ui,
        "Ziarno",
        modified,
        Some("Losowy rozrzut kształtu bali i strzechy."),
        |ui| {
            let dice = theme::icon_btn(ui, ic::DICE_FIVE, false, "Losuj ziarno").clicked();
            let changed = theme::num_field(ui, &mut seed, 0.0..=99_999.0, 1.0, 0, "", modified).changed();
            (changed, dice)
        },
    );
    if changed {
        editor.set_seed(seed);
    }
    if dice {
        editor.randomize_seed();
    }
}

fn body<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    Frame::new()
        .inner_margin(Margin {
            left: 10,
            right: 12,
            top: 8,
            bottom: 10,
        })
        .show(ui, add)
        .inner
}

/// The inspector (right): parameters of the current stage, then the selected element.
pub(crate) fn inspector(ui: &mut egui::Ui, editor: &mut Editor, view: &mut View, max_height: f32) {
    let stage = view.stage;
    theme::panel_header(ui, Some(stage_icon(stage)), stage.label(), |ui| {
        if theme::icon_btn(ui, ic::X, false, "Zamknij inspektor (N)").clicked() {
            view.inspector_open = false;
        }
    });
    egui::ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
        body(ui, |ui| {
            if stage == Stage::Outline {
                seed_row(ui, editor);
            }
            for param in PARAMS.iter().filter(|param| param.stage == stage) {
                param_row(ui, editor, param);
            }
        });
        if let Some(id) = editor.selected.clone() {
            element_section(ui, editor, &id);
        }
    });
    let any_modified = PARAMS
        .iter()
        .filter(|param| param.stage == stage)
        .any(|param| editor.document.recipe().float(param.key) != editor.defaults.float(param.key));
    if footer_link(ui, "Przywróć domyślne", any_modified) {
        for param in PARAMS.iter().filter(|param| param.stage == stage) {
            let value = editor.defaults.float(param.key);
            editor.run(Command::SetRecipeParam {
                key: param.key.to_owned(),
                value: value.map(procedura_core::Value::Float),
            });
        }
    }
}

fn stage_icon(stage: Stage) -> &'static str {
    match stage {
        Stage::Outline => ic::BOUNDING_BOX,
        Stage::Walls => ic::WALL,
        Stage::Openings => ic::DOOR,
        Stage::Roof => ic::HOUSE_LINE,
    }
}

fn element_section(ui: &mut egui::Ui, editor: &mut Editor, id: &ElementId) {
    theme::hline(ui);
    let Some(element) = editor.document.tree().element(id).cloned() else {
        body(ui, |ui| {
            ui.label(RichText::new("Zaznaczony element zniknął po regeneracji.").color(WARN));
        });
        return;
    };
    body(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(kind_icon(element.kind)).color(ACCENT).size(15.0));
            ui.label(RichText::new(&element.name).family(theme::bold()).size(13.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(kind_label(element.kind))
                        .font(theme::mono(11.5))
                        .color(DIM),
                );
            });
        });
        let mut offset = element.offset;
        let mut moved = false;
        for (label, value) in [
            ("Przesunięcie X", &mut offset.x),
            ("Przesunięcie Y", &mut offset.y),
            ("Przesunięcie Z", &mut offset.z),
        ] {
            let modified = value.abs() > 1e-9;
            moved |= theme::prop_row(ui, label, modified, None, |ui| {
                theme::num_field(ui, value, -5.0..=5.0, 0.01, 2, "m", modified).changed()
            });
        }
        if moved {
            editor.set_offset(id, DVec3::new(offset.x, offset.y, offset.z));
        }
        let mut visible = !element.hidden;
        let toggled = theme::prop_row(ui, "Widoczny", element.hidden, None, |ui| {
            theme::toggle(ui, &mut visible).changed()
        });
        if toggled {
            editor.set_hidden(id, !visible);
        }
        if !editor.document.orphaned_edits().is_empty() {
            ui.label(
                RichText::new(format!("Osierocone edycje: {}", editor.document.orphaned_edits().len())).color(WARN),
            );
        }
    });
}

fn footer_link(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    theme::hline(ui);
    let mut clicked = false;
    Frame::new()
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 8,
            bottom: 10,
        })
        .show(ui, |ui| {
            let colour = if enabled { TEXT } else { FAINT };
            let label = egui::Label::new(RichText::new(text).size(13.5).color(colour)).sense(Sense::click());
            clicked = ui.add_enabled(enabled, label).clicked();
        });
    clicked
}
