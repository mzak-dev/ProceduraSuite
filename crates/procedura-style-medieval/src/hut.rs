//! Log hut with a vestibule (sień) and a main room (izba).

use procedura_arch::keys;
use procedura_core::{Element, ElementId, ElementKind, ElementTree, Error, Generator, Recipe, Result, Value};

/// Template name of the log hut with vestibule.
pub const HUT_TEMPLATE: &str = "hut-log-vestibule";

/// Recipe with all parameters of the hut set to their defaults.
pub fn default_hut_recipe(seed: u32) -> Recipe {
    let mut recipe = Recipe::new(HUT_TEMPLATE, seed);
    for (key, value) in [
        ("width", 6.0),
        ("depth", 4.5),
        ("wall_height", 2.2),
        ("wall_thickness", 0.24),
        ("vestibule_width", 2.0),
        ("door_width", 0.9),
        ("door_height", 1.9),
        ("window_width", 0.5),
        ("window_height", 0.4),
        ("window_sill", 1.1),
        ("roof_pitch", 45.0),
        ("roof_overhang", 0.4),
        ("plinth_height", 0.22),
    ] {
        recipe.params.insert(key.to_owned(), Value::Float(value));
    }
    recipe
}

/// Generator of the log hut template.
#[derive(Debug, Default, Clone, Copy)]
pub struct HutGenerator;

struct Hut {
    width: f64,
    depth: f64,
    height: f64,
    thickness: f64,
    vestibule: f64,
    door_width: f64,
    door_height: f64,
    window_width: f64,
    window_height: f64,
    window_sill: f64,
    pitch: f64,
    overhang: f64,
    plinth: f64,
    seed: f64,
}

impl Hut {
    fn from_recipe(recipe: &Recipe) -> Result<Self> {
        let get = |key: &str| {
            recipe
                .float(key)
                .ok_or_else(|| Error::Generation(format!("missing numeric parameter `{key}`")))
        };
        let hut = Self {
            width: get("width")?,
            depth: get("depth")?,
            height: get("wall_height")?,
            thickness: get("wall_thickness")?,
            vestibule: get("vestibule_width")?,
            door_width: get("door_width")?,
            door_height: get("door_height")?,
            window_width: get("window_width")?,
            window_height: get("window_height")?,
            window_sill: get("window_sill")?,
            pitch: get("roof_pitch")?,
            overhang: get("roof_overhang")?,
            plinth: get("plinth_height")?,
            seed: f64::from(recipe.seed),
        };
        hut.validate()?;
        Ok(hut)
    }

    fn validate(&self) -> Result<()> {
        let fail = |message: &str| Err(Error::Generation(message.to_owned()));
        if self.thickness < 0.05 || self.thickness > 0.6 {
            return fail("wall_thickness must be between 0.05 and 0.6 m");
        }
        if self.width < 3.0 || self.depth < 2.5 {
            return fail("hut is smaller than 3.0 x 2.5 m");
        }
        if self.vestibule < self.door_width + 0.6 || self.vestibule > self.width - 2.0 {
            return fail("vestibule_width must fit the door and leave a main room of at least 2 m");
        }
        if self.door_height > self.height - 0.15 || self.window_sill + self.window_height > self.height - 0.15 {
            return fail("openings must stay below the wall top");
        }
        if !(10.0..=70.0).contains(&self.pitch) {
            return fail("roof_pitch must be between 10 and 70 degrees");
        }
        Ok(())
    }
}

fn id(path: &str) -> ElementId {
    ElementId::semantic(path)
}

impl Generator for HutGenerator {
    fn generate(&self, recipe: &Recipe) -> Result<ElementTree> {
        if recipe.template != HUT_TEMPLATE {
            return Err(Error::Generation(format!("unknown template `{}`", recipe.template)));
        }
        let hut = Hut::from_recipe(recipe)?;
        let mut tree = ElementTree::new();
        let building = id("building");
        let level = id("level0");
        tree.insert(Element::new(building.clone(), ElementKind::Building, "Budynek", None));
        tree.insert(Element::new(
            level.clone(),
            ElementKind::Level,
            "Poziom 0",
            Some(building.clone()),
        ));
        add_rooms_and_floor(&mut tree, &hut, &level);
        add_walls(&mut tree, &hut, &level);
        add_openings(&mut tree, &hut);
        add_plinth(&mut tree, &hut, &level);
        add_roof(&mut tree, &hut, &building);

        let hearth = Element::new(id("level0/hearth"), ElementKind::Part, "Palenisko", Some(level.clone()))
            .with_float(keys::CX, hut.width / 2.0 - hut.thickness - 0.7)
            .with_float(keys::CZ, -hut.depth / 2.0 + hut.thickness + 0.7)
            .with_float(keys::SIZE_X, 1.1)
            .with_float(keys::SIZE_Z, 1.1)
            .with_float(keys::HEIGHT, 0.3)
            .with_float(keys::BASE, hut.plinth)
            .with_text(keys::MATERIAL, "stone");
        tree.insert(hearth);
        Ok(tree)
    }
}

fn add_rooms_and_floor(tree: &mut ElementTree, hut: &Hut, level: &ElementId) {
    let (w, d, t) = (hut.width, hut.depth, hut.thickness);
    let partition_x = -w / 2.0 + hut.vestibule;
    let rooms = [
        ("sien", "Sień", "vestibule", -w / 2.0 + t, partition_x),
        ("izba", "Izba", "main room", partition_x, w / 2.0 - t),
    ];
    for (key, name, function, x0, x1) in rooms {
        let room = Element::new(
            id(&format!("level0/room/{key}")),
            ElementKind::Room,
            name,
            Some(level.clone()),
        )
        .with_float(keys::X0, x0)
        .with_float(keys::X1, x1)
        .with_float(keys::Z0, -d / 2.0 + t)
        .with_float(keys::Z1, d / 2.0 - t)
        .with_text("function", function);
        tree.insert(room);
    }
    let floor = Element::new(id("level0/floor"), ElementKind::Slab, "Klepisko", Some(level.clone()))
        .with_float(keys::CX, 0.0)
        .with_float(keys::CZ, 0.0)
        .with_float(keys::SIZE_X, w - t)
        .with_float(keys::SIZE_Z, d - t)
        .with_float(keys::THICKNESS, 0.1)
        .with_float(keys::BASE, hut.plinth)
        .with_text(keys::MATERIAL, "clay");
    tree.insert(floor);
}

/// Four outer walls run corner to corner on their centre lines and their logs pass the corners; the side walls
/// are shifted by half a course so the joints interlock. The partition stops inside the outer walls.
fn add_walls(tree: &mut ElementTree, hut: &Hut, level: &ElementId) {
    let (w, d, t) = (hut.width, hut.depth, hut.thickness);
    let (x_edge, z_edge) = (w / 2.0 - t / 2.0, d / 2.0 - t / 2.0);
    let partition_x = -w / 2.0 + hut.vestibule;
    let corner = t / 2.0 + 0.2;
    // key, name, start, end, protrude, phase
    let walls = [
        (
            "front",
            "Ściana frontowa",
            (-x_edge, z_edge),
            (x_edge, z_edge),
            corner,
            0.0,
        ),
        (
            "back",
            "Ściana tylna",
            (-x_edge, -z_edge),
            (x_edge, -z_edge),
            corner,
            0.0,
        ),
        (
            "left",
            "Ściana lewa",
            (-x_edge, -z_edge),
            (-x_edge, z_edge),
            corner,
            1.0,
        ),
        (
            "right",
            "Ściana prawa",
            (x_edge, -z_edge),
            (x_edge, z_edge),
            corner,
            1.0,
        ),
        (
            "partition",
            "Ścianka działowa",
            (partition_x, -z_edge),
            (partition_x, z_edge),
            0.0,
            1.0,
        ),
    ];
    for (key, name, (x0, z0), (x1, z1), protrude, phase) in walls {
        let wall = Element::new(
            id(&format!("level0/wall/{key}")),
            ElementKind::Wall,
            name,
            Some(level.clone()),
        )
        .with_float(keys::X0, x0)
        .with_float(keys::Z0, z0)
        .with_float(keys::X1, x1)
        .with_float(keys::Z1, z1)
        .with_float(keys::HEIGHT, hut.height)
        .with_float(keys::THICKNESS, t)
        .with_float(keys::BASE, hut.plinth)
        .with_float(keys::PROTRUDE, protrude)
        .with_float(keys::PHASE, phase)
        .with_float("seed", hut.seed)
        .with_text(keys::MATERIAL, "log");
        tree.insert(wall);
    }
}

fn add_openings(tree: &mut ElementTree, hut: &Hut) {
    let (w, d, t) = (hut.width, hut.depth, hut.thickness);
    // Wall-local positions are measured from the wall start, which is `t / 2` inside the outer face.
    let main_room_centre = hut.vestibule + (w - hut.vestibule) / 2.0 - t / 2.0;
    add_door(
        tree,
        "level0/wall/front",
        "entrance",
        "Drzwi wejściowe",
        hut.vestibule / 2.0 - t / 2.0,
        hut,
        1.0,
    );
    add_door(
        tree,
        "level0/wall/partition",
        "interior",
        "Drzwi do izby",
        (d - t) / 2.0,
        hut,
        -1.0,
    );
    for wall in ["front", "back"] {
        let opening = Element::new(
            id(&format!("level0/wall/{wall}/window")),
            ElementKind::Opening,
            "Okienko",
            Some(id(&format!("level0/wall/{wall}"))),
        )
        .with_float(keys::ALONG, main_room_centre)
        .with_float(keys::WIDTH, hut.window_width)
        .with_float(keys::OPENING_HEIGHT, hut.window_height)
        .with_float(keys::SILL, hut.window_sill)
        .with_text("opening_kind", "window");
        tree.insert(opening);
    }
}

/// Fieldstone rows under the outer walls and a stone step in front of the entrance.
fn add_plinth(tree: &mut ElementTree, hut: &Hut, level: &ElementId) {
    let (w, d, t) = (hut.width, hut.depth, hut.thickness);
    let (x_edge, z_edge) = (w / 2.0 - t / 2.0, d / 2.0 - t / 2.0);
    let rows = [
        ("front", 0.0, z_edge, w + 0.1, t + 0.1),
        ("back", 0.0, -z_edge, w + 0.1, t + 0.1),
        ("left", -x_edge, 0.0, t + 0.1, d - t),
        ("right", x_edge, 0.0, t + 0.1, d - t),
    ];
    for (key, cx, cz, size_x, size_z) in rows {
        let part = Element::new(
            id(&format!("level0/plinth/{key}")),
            ElementKind::Part,
            "Podmurówka",
            Some(level.clone()),
        )
        .with_float(keys::CX, cx)
        .with_float(keys::CZ, cz)
        .with_float(keys::SIZE_X, size_x)
        .with_float(keys::SIZE_Z, size_z)
        .with_float(keys::HEIGHT, hut.plinth)
        .with_float("seed", hut.seed)
        .with_text(keys::MATERIAL, "stone");
        let mut part = part;
        part.params.insert("rubble".to_owned(), Value::Bool(true));
        tree.insert(part);
    }
    let door_x = -w / 2.0 + hut.vestibule / 2.0;
    let step = Element::new(
        id("level0/entrance-step"),
        ElementKind::Part,
        "Kamień progowy",
        Some(level.clone()),
    )
    .with_float(keys::CX, door_x)
    .with_float(keys::CZ, d / 2.0 + 0.3)
    .with_float(keys::SIZE_X, hut.door_width + 0.3)
    .with_float(keys::SIZE_Z, 0.6)
    .with_float(keys::HEIGHT, hut.plinth * 0.5)
    .with_text(keys::MATERIAL, "stone");
    tree.insert(step);
}

fn add_roof(tree: &mut ElementTree, hut: &Hut, building: &ElementId) {
    let (w, d, t) = (hut.width, hut.depth, hut.thickness);
    // The roof rests 0.3 m above the wall tops so log ends running past the corners stay under the thatch.
    let eave_y = hut.plinth + hut.height + 0.3;
    let roof = Element::new(id("roof"), ElementKind::Roof, "Dach", Some(building.clone()))
        .with_float(keys::CX, 0.0)
        .with_float(keys::CZ, 0.0)
        .with_float(keys::SIZE_X, w)
        .with_float(keys::SIZE_Z, d)
        .with_float(keys::PITCH, hut.pitch)
        .with_float(keys::OVERHANG, hut.overhang)
        .with_float(keys::EAVE_Y, eave_y)
        .with_float("seed", hut.seed)
        .with_text(keys::MATERIAL, "thatch");
    tree.insert(roof);

    for (key, name, sign) in [("left", "Szczyt lewy", -1.0), ("right", "Szczyt prawy", 1.0)] {
        let mut gable = Element::new(
            id(&format!("roof/gable/{key}")),
            ElementKind::Part,
            name,
            Some(id("roof")),
        )
        .with_float(keys::CX, sign * (w / 2.0 - t / 2.0))
        .with_float(keys::CZ, 0.0)
        .with_float(keys::SIZE_Z, d - t)
        .with_float(keys::PITCH, hut.pitch)
        .with_float(keys::EAVE_Y, eave_y)
        .with_float("drop", 0.3)
        .with_float(keys::THICKNESS, t)
        .with_text(keys::MATERIAL, "planks");
        gable.params.insert("gable".to_owned(), Value::Bool(true));
        tree.insert(gable);
    }

    let rise = d / 2.0 * hut.pitch.to_radians().tan();
    let main_room_centre = hut.vestibule + (w - hut.vestibule) / 2.0;
    let smoke_hole = Element::new(id("roof/smoke-hole"), ElementKind::Part, "Dymnik", Some(id("roof")))
        .with_float(keys::CX, main_room_centre - w / 2.0)
        .with_float(keys::CZ, 0.0)
        .with_float(keys::SIZE_X, 0.45)
        .with_float(keys::SIZE_Z, 0.45)
        .with_float(keys::HEIGHT, 0.5)
        .with_float(keys::BASE, eave_y + rise - 0.12)
        .with_text(keys::MATERIAL, "planks");
    tree.insert(smoke_hole);
}

fn add_door(tree: &mut ElementTree, wall: &str, key: &str, name: &str, along: f64, hut: &Hut, hinge_side: f64) {
    let opening_id = id(&format!("{wall}/{key}"));
    let opening = Element::new(opening_id.clone(), ElementKind::Opening, name, Some(id(wall)))
        .with_float(keys::ALONG, along)
        .with_float(keys::WIDTH, hut.door_width)
        .with_float(keys::OPENING_HEIGHT, hut.door_height)
        .with_float(keys::SILL, 0.0)
        .with_text("opening_kind", "door");
    tree.insert(opening);
    let mut leaf = Element::new(
        id(&format!("{wall}/{key}/leaf")),
        ElementKind::Part,
        "Skrzydło drzwi",
        Some(opening_id),
    )
    .with_float(keys::HINGE_SIDE, hinge_side)
    .with_float(keys::THICKNESS, 0.05)
    .with_float("seed", hut.seed)
    .with_text(keys::MATERIAL, "planks");
    leaf.params.insert("leaf".to_owned(), Value::Bool(true));
    tree.insert(leaf);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use procedura_arch::build_meshes;
    use procedura_core::{Command, Document};

    use super::*;

    #[test]
    fn default_hut_has_two_rooms_five_walls_and_a_roof() {
        let tree = HutGenerator.generate(&default_hut_recipe(1)).expect("generate");
        let count = |kind: ElementKind| tree.iter().filter(|element| element.kind == kind).count();
        assert_eq!(count(ElementKind::Room), 2);
        assert_eq!(count(ElementKind::Wall), 5);
        assert_eq!(count(ElementKind::Roof), 1);
        assert_eq!(count(ElementKind::Opening), 4);
        assert_eq!(count(ElementKind::Part), 4 + 1 + 2 + 1 + 2 + 1);
    }

    #[test]
    fn doors_fit_a_walking_capsule() {
        let tree = HutGenerator.generate(&default_hut_recipe(1)).expect("generate");
        let doors: Vec<_> = tree.iter().filter(|e| e.text("opening_kind") == Some("door")).collect();
        assert_eq!(doors.len(), 2);
        for door in doors {
            assert!(door.float(keys::OPENING_HEIGHT).unwrap_or(0.0) >= 1.8, "{}", door.name);
            assert!(door.float(keys::WIDTH).unwrap_or(0.0) >= 0.8, "{}", door.name);
        }
    }

    #[test]
    fn meshes_are_closed_enough_to_have_positive_volume() {
        let tree = HutGenerator.generate(&default_hut_recipe(1)).expect("generate");
        let meshes = build_meshes(&tree);
        assert!(meshes.len() >= 8);
        for element in &meshes {
            assert!(!element.mesh.is_empty(), "{}", element.name);
            assert!(
                element.mesh.signed_volume() > 0.0,
                "{} has inward winding",
                element.name
            );
        }
    }

    #[test]
    fn moving_a_window_edit_changes_the_wall_mesh() {
        let mut document = Document::new(default_hut_recipe(1), Arc::new(HutGenerator)).expect("generate");
        let before = build_meshes(document.tree());
        document
            .add_edit(procedura_core::Edit::Translate {
                target: id("level0/wall/front/window"),
                delta: glam::DVec3::new(0.5, 0.0, 0.0),
            })
            .expect("move window");
        let after = build_meshes(document.tree());
        let wall = |meshes: &[procedura_arch::ElementMesh]| {
            meshes
                .iter()
                .find(|m| m.id == id("level0/wall/front"))
                .map(|m| m.mesh.clone())
        };
        assert_ne!(wall(&before), wall(&after));
    }

    #[test]
    fn rejects_unusable_recipes() {
        let mut document = Document::new(default_hut_recipe(1), Arc::new(HutGenerator)).expect("generate");
        let result = document.execute(Command::SetRecipeParam {
            key: "door_height".to_owned(),
            value: Some(Value::Float(2.3)),
        });
        assert!(result.is_err());
        assert_eq!(document.recipe().float("door_height"), Some(1.9));
    }
}
