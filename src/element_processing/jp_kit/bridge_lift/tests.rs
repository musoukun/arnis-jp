use super::*;
use crate::coordinate_system::geographic::LLBBox;
use crate::osm_parser::ProcessedWay;
use std::collections::HashMap;
use std::path::PathBuf;

const DECK: i32 = 8;

fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// 西の端 x=20 から東へ伸びる、幅5の歩道橋。端の点がエレベーター。
struct Town {
    xzbbox: XZBBox,
    decks: BridgeSurfaceMap,
    buildings: CoordinateBitmap,
    roads: CoordinateBitmap,
    tags: Vec<(&'static str, &'static str)>,
}

impl Town {
    fn new() -> Self {
        let xzbbox = XZBBox::rect_from_min_max(0, 0, 80, 80).unwrap();
        let mut decks = BridgeSurfaceMap::empty();
        for x in 20..=60 {
            for z in 38..=42 {
                decks.insert_deck(x, z, DECK);
            }
        }
        Self {
            decks,
            buildings: CoordinateBitmap::new(&xzbbox),
            roads: CoordinateBitmap::new(&xzbbox),
            tags: vec![("highway", "footway"), ("bridge", "yes"), ("layer", "1")],
            xzbbox,
        }
    }

    fn fill(map: &mut CoordinateBitmap, x0: i32, z0: i32, x1: i32, z1: i32) {
        for x in x0..=x1 {
            for z in z0..=z1 {
                map.set(x, z);
            }
        }
    }

    fn elements(&self) -> Vec<ProcessedElement> {
        let point = |id, x, z, t: &[(&str, &str)]| ProcessedNode {
            id,
            tags: tags(t).into(),
            x,
            z,
        };
        let lift = point(1, 20, 40, &[("highway", "elevator")]);
        vec![
            ProcessedElement::Node(lift.clone()),
            ProcessedElement::Way(ProcessedWay {
                id: 10,
                nodes: vec![lift, point(2, 60, 40, &[])],
                tags: tags(&self.tags),
            }),
        ]
    }

    fn with<T>(&self, run: impl FnOnce(&mut WorldEditor, Vec<BridgeLift>) -> T) -> T {
        let llbbox = LLBBox::new(34.55, 135.50, 34.56, 135.51).unwrap();
        let mut editor = WorldEditor::new(PathBuf::from("/dev/null/unused"), &self.xzbbox, llbbox);
        let none = CoordinateBitmap::new(&self.xzbbox);
        let lifts = plan(
            &self.elements(),
            &Site {
                editor: &editor,
                xzbbox: &self.xzbbox,
                bridges: &self.decks,
                building_footprints: &self.buildings,
                road_mask: &self.roads,
                tunnel_footprint: &none,
                taken: &|_, _| false,
            },
            1.0,
        );
        run(&mut editor, lifts)
    }
}

#[test]
fn a_lift_stands_off_the_deck_near_its_node() {
    Town::new().with(|_, lifts| {
        assert_eq!(lifts.len(), 1);
        let lift = &lifts[0];
        assert_eq!((lift.deck, lift.street), (DECK, 0));
        let town = Town::new();
        for (x, z) in footprint(lift.front, lift.e) {
            assert!(!town.decks.contains(x, z), "({x}, {z}) は橋の床");
            assert!((x - 20).abs() + (z - 40).abs() < 20);
        }
        assert!(lift.joined.len() >= 2);
    });
}

#[test]
fn a_lift_keeps_off_roads_and_buildings() {
    let mut town = Town::new();
    Town::fill(&mut town.roads, 0, 0, 80, 37);
    Town::fill(&mut town.buildings, 0, 38, 19, 80);
    town.with(|_, lifts| {
        assert_eq!(lifts[0].e, (0, 1), "北は道路、西は建物なので、南に建つ");
    });
    Town::fill(&mut town.buildings, 0, 43, 80, 80);
    town.with(|_, lifts| assert!(lifts.is_empty(), "空き地が無ければ建てない"));
}

#[test]
fn only_a_footbridge_gets_a_lift() {
    let mut town = Town::new();
    town.tags = vec![("highway", "footway")];
    assert!(bridge_lift_nodes(&town.elements()).is_empty());
    town.with(|_, lifts| assert!(lifts.is_empty()));
    assert!(bridge_lift_nodes(&Town::new().elements()).contains(&1));
}

fn name_at(editor: &WorldEditor, lift: &BridgeLift, (j, l): Xz, y: i32) -> String {
    let (x, z) = lift.at(j, l);
    let block = editor.get_block_absolute(x, y, z);
    let name = block.as_ref().map_or("air", |b| b.name());
    name.trim_start_matches("minecraft:").to_string()
}

/// 1階の口からかごまでと、かごから橋の床までに、扉のほかに体がぶつかる物が無い。
#[test]
fn a_rider_walks_from_the_street_to_the_deck() {
    Town::new().with(|editor, lifts| {
        let lift = &lifts[0];
        render(editor, lift, 1);
        let name = |j: i32, l: i32, y: i32| name_at(editor, lift, (j, l), y);
        for l in [-1, 0] {
            for y in [1, 2, DECK + 1, DECK + 2] {
                for j in 0..LANDING {
                    let joined = y < DECK || j > 0 || lift.joined.contains(&l);
                    assert!(!joined || name(j, l, y) == "air", "j={j} l={l} y={y}");
                }
                assert_eq!(name(BridgeLift::WALL, l, y), "barrier", "閉じた扉");
            }
            for j in 0..=BridgeLift::WALL {
                assert_eq!(name(j, l, DECK), "smooth_stone", "橋の高さの床 j={j}");
            }
        }
        for &l in &lift.joined {
            assert_eq!(name(-1, l, DECK + 1), "air", "手すりに開けた口");
        }
    });
}

/// 縦穴は幅4・奥行き3で、1階の床の上から天井まで何も無い。まわりは壁でふさがっている。
#[test]
fn the_shaft_is_clear_and_walled_all_the_way_up() {
    Town::new().with(|editor, lifts| {
        let lift = &lifts[0];
        render(editor, lift, 1);
        for y in 1..=DECK + OPENING {
            for j in BridgeLift::WALL..=BridgeLift::BACK {
                for l in LEFT..=RIGHT {
                    let name = name_at(editor, lift, (j, l), y);
                    let inside = (LEFT + 1..RIGHT).contains(&l)
                        && (BridgeLift::WALL + 1..BridgeLift::BACK).contains(&j);
                    assert_eq!(name == "light", inside, "j={j} l={l} y={y}: {name}");
                    assert_ne!(name, "air", "j={j} l={l} y={y}");
                }
            }
        }
    });
}

/// 塔は幅6。かごの真ん中は、縦穴の真ん中にある。どの向きに建っても同じ。
#[test]
fn the_car_stands_in_the_middle_of_a_narrow_tower() {
    assert_eq!(RIGHT - LEFT + 1, 6);
    for e in DIRS {
        let lift = BridgeLift {
            front: (30, 30),
            e,
            street: 0,
            deck: DECK,
            joined: vec![-1, 0],
        };
        let cells: Vec<Xz> = (BridgeLift::WALL + 1..BridgeLift::BACK)
            .flat_map(|j| (LEFT + 1..RIGHT).map(move |l| (j, l)))
            .map(|(j, l)| lift.at(j, l))
            .collect();
        let middle = |axis: fn(&Xz) -> i32| {
            let sum: i32 = cells.iter().map(axis).sum();
            f64::from(sum) / cells.len() as f64 + 0.5
        };
        let car = lift.car(1);
        assert_eq!(car.centre, (middle(|c| c.0), middle(|c| c.1)), "{e:?}");
        assert_eq!(car.out, (-e.0, -e.1));
        assert_eq!(car.floors, [1, DECK + 1]);
    }
}

#[test]
fn the_entrance_carries_one_sign() {
    Town::new().with(|editor, lifts| {
        render(editor, &lifts[0], 1);
        let signs = editor.entities_of("minecraft:text_display");
        let named = signs.iter().filter(|s| !s.contains_key("Tags")).count();
        assert_eq!(named, 1);
        assert_eq!(editor.entities_of("minecraft:item_display").len(), 1);
    });
}
