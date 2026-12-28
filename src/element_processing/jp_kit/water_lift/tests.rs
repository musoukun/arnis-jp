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

    fn with<T>(&self, run: impl FnOnce(&mut WorldEditor, Vec<WaterLift>) -> T) -> T {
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
fn only_a_footbridge_gets_a_water_lift() {
    let mut town = Town::new();
    town.tags = vec![("highway", "footway")];
    assert!(bridge_lift_nodes(&town.elements()).is_empty());
    town.with(|_, lifts| assert!(lifts.is_empty()));
    assert!(bridge_lift_nodes(&Town::new().elements()).contains(&1));
}

/// 感圧板は上りの扉の前だけ。下りの扉は開いたままなので、塔の中から出られる。
#[test]
fn the_way_in_opens_by_a_plate_and_the_way_out_stays_open() {
    Town::new().with(|editor, lifts| {
        let lift = &lifts[0];
        render(editor, lift);
        for l in [-2, -1, 1, 2] {
            let (x, z) = lift.at(WaterLift::WALL, l);
            for y in 1..=2 {
                assert_eq!(editor.get_block_absolute(x, y, z), Some(IRON_DOOR));
                let Some(fastnbt::Value::Compound(p)) = editor.block_properties_absolute(x, y, z)
                else {
                    panic!("扉の向きが無い")
                };
                let open = p["open"].as_str().unwrap();
                assert_eq!(open, if l < 0 { "false" } else { "true" });
            }
            let (x, z) = lift.at(WaterLift::WALL - 1, l);
            let plate = editor.get_block_absolute(x, 1, z) == Some(STONE_PRESSURE_PLATE);
            assert_eq!(plate, l < 0);
        }
        assert_eq!(editor.entities_of("minecraft:text_display").len(), 1);
    });
}

/// 地面の口から入り、縦穴を通って、橋の床まで、体がぶつからずに行ける。水は塔の外へ漏れない。
#[test]
fn both_shafts_run_from_the_street_to_the_deck_without_a_leak() {
    Town::new().with(|editor, lifts| {
        let lift = &lifts[0];
        render(editor, lift);
        let name = |j: i32, l: i32, y: i32| {
            let (x, z) = lift.at(j, l);
            let block = editor.get_block_absolute(x, y, z);
            let name = block.as_ref().map_or("air", |b| b.name());
            name.trim_start_matches("minecraft:").to_string()
        };
        let open = |n: &str| {
            ["air", "bubble_column", "iron_door", "stone_pressure_plate"].contains(&n)
                || n.ends_with("_sign")
        };
        for l in [-2, -1, 1, 2] {
            for y in 1..=2 {
                for j in 0..=4 {
                    let n = name(j, l, y);
                    assert!(open(&n), "1階 j={j} l={l} y={y}: {n}");
                }
            }
            let base = if l < 0 { "soul_sand" } else { "magma_block" };
            for j in 3..=4 {
                assert_eq!(name(j, l, 0), base);
                for y in 1..=DECK {
                    assert_eq!(name(j, l, y), "bubble_column");
                }
            }
            for j in 1..=4 {
                for y in DECK + 1..=DECK + 2 {
                    assert!(open(&name(j, l, y)), "橋の高さ j={j} l={l}");
                }
            }
            assert_eq!(name(1, l, DECK), "smooth_stone", "橋の上の床");
        }
        for &l in &lift.joined {
            assert!(open(&name(0, l, DECK + 1)) && open(&name(-1, l, DECK + 1)));
        }
        // 泡のとなりは、壁か泡か看板。
        for l in [-2, -1, 1, 2] {
            for j in 3..=4 {
                for y in 1..=DECK {
                    for (dj, dl) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        assert_ne!(name(j + dj, l + dl, y), "air", "j={j} l={l} y={y}");
                    }
                }
            }
        }
    });
}
