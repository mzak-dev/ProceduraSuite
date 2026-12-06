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
        ("wall_thickness", 0.22),
        ("vestibule_width", 2.0),
        ("door_width", 0.9),
        ("door_height", 1.9),
        ("window_width", 0.5),
        ("window_height", 0.4),
        ("window_sill", 1.1),
        ("roof_pitch", 45.0),
        ("roof_overhang", 0.35),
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
        let (w, d, t) = (hut.width, hut.depth, hut.thickness);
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

        // Rooms: inner rectangles; the partition wall sits on their shared edge.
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
            .with_float(keys::SIZE_X, w)
            .with_float(keys::SIZE_Z, d)
            .with_float(keys::THICKNESS, 0.1)
            .with_text(keys::MATERIAL, "clay");
        tree.insert(floor);

        // Walls: front and back run the full width, the sides and the partition fit between them.
        let walls = [
            (
                "front",
                "Ściana frontowa",
                (-w / 2.0, d / 2.0 - t / 2.0),
                (w / 2.0, d / 2.0 - t / 2.0),
            ),
            (
                "back",
                "Ściana tylna",
                (-w / 2.0, -d / 2.0 + t / 2.0),
                (w / 2.0, -d / 2.0 + t / 2.0),
            ),
            (
                "left",
                "Ściana lewa",
                (-w / 2.0 + t / 2.0, -d / 2.0 + t),
                (-w / 2.0 + t / 2.0, d / 2.0 - t),
            ),
            (
                "right",
                "Ściana prawa",
                (w / 2.0 - t / 2.0, -d / 2.0 + t),
                (w / 2.0 - t / 2.0, d / 2.0 - t),
            ),
            (
                "partition",
                "Ścianka działowa",
                (partition_x, -d / 2.0 + t),
                (partition_x, d / 2.0 - t),
            ),
        ];
        for (key, name, (x0, z0), (x1, z1)) in walls {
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
            .with_text(keys::MATERIAL, "log");
            tree.insert(wall);
        }

        let main_room_centre = hut.vestibule + (w - hut.vestibule) / 2.0;
        add_door(
            &mut tree,
            "level0/wall/front",
            "entrance",
            "Drzwi wejściowe",
            hut.vestibule / 2.0,
            &hut,
            1.0,
        );
        add_door(
            &mut tree,
            "level0/wall/partition",
            "interior",
            "Drzwi do izby",
            (d - 2.0 * t) / 2.0,
            &hut,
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

        let hearth = Element::new(id("level0/hearth"), ElementKind::Part, "Palenisko", Some(level.clone()))
            .with_float(keys::CX, w / 2.0 - t - 0.7)
            .with_float(keys::CZ, -d / 2.0 + t + 0.7)
            .with_float(keys::SIZE_X, 1.1)
            .with_float(keys::SIZE_Z, 1.1)
            .with_float(keys::HEIGHT, 0.3)
            .with_text(keys::MATERIAL, "clay");
        tree.insert(hearth);

        let roof = Element::new(id("roof"), ElementKind::Roof, "Dach", Some(building.clone()))
            .with_float(keys::CX, 0.0)
            .with_float(keys::CZ, 0.0)
            .with_float(keys::SIZE_X, w)
            .with_float(keys::SIZE_Z, d)
            .with_float(keys::PITCH, hut.pitch)
            .with_float(keys::OVERHANG, hut.overhang)
            .with_float(keys::EAVE_Y, hut.height)
            .with_float(keys::THICKNESS, 0.15)
            .with_float("gable_thickness", t)
            .with_text(keys::MATERIAL, "thatch");
        tree.insert(roof);

        let rise = d / 2.0 * hut.pitch.to_radians().tan();
        let smoke_hole = Element::new(id("roof/smoke-hole"), ElementKind::Part, "Dymnik", Some(id("roof")))
            .with_float(keys::CX, main_room_centre - w / 2.0)
            .with_float(keys::CZ, 0.0)
            .with_float(keys::SIZE_X, 0.4)
            .with_float(keys::SIZE_Z, 0.4)
            .with_float(keys::HEIGHT, 0.45)
            .with_float(keys::BASE, hut.height + rise - 0.1)
            .with_text(keys::MATERIAL, "planks");
        tree.insert(smoke_hole);
        Ok(tree)
    }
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
