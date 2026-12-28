use super::*;
use crate::block_definitions::AIR;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use crate::element_processing::bridge_styles::BridgeOutlineIndex;
use crate::element_processing::bridges::BridgeStructureMap;
use crate::element_processing::highways::HighwayConnectivityMap;
use crate::element_processing::rail_track::RailJoins;
use crate::element_processing::stations::{carve_voids, StationIndex};
use crate::floodfill_cache::CoordinateBitmap;
use crate::world_editor::WorldEditor;
use std::collections::HashSet;
use std::path::PathBuf;

const ENTRANCE: &[(&str, &str)] = &[("railway", "subway_entrance"), ("ref", "1")];

fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn node(id: u64, x: i32, z: i32, t: &[(&str, &str)]) -> ProcessedElement {
    ProcessedElement::Node(ProcessedNode {
        id,
        tags: tags(t).into(),
        x,
        z,
    })
}

fn way(id: u64, pts: &[Xz], t: &[(&str, &str)]) -> ProcessedElement {
    let nodes = pts
        .iter()
        .enumerate()
        .map(|(i, &(x, z))| ProcessedNode {
            id: id * 100 + i as u64,
            tags: Default::default(),
            x,
            z,
        })
        .collect();
    ProcessedElement::Way(ProcessedWay {
        id,
        nodes,
        tags: tags(t),
    })
}

fn rect(x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Xz> {
    vec![(x0, z0), (x1, z0), (x1, z1), (x0, z1), (x0, z0)]
}

fn editor_on(xzbbox: &XZBBox) -> WorldEditor<'_> {
    let llbbox = LLBBox::new(34.55, 135.50, 34.56, 135.51).unwrap();
    WorldEditor::new(PathBuf::from("/dev/null/unused"), xzbbox, llbbox)
}

/// 平らな地面の街。`buildings` は建物の外形、`roads` は車道の四角。
struct Town {
    xzbbox: XZBBox,
    elements: Vec<ProcessedElement>,
    buildings: Vec<(i32, i32, i32, i32)>,
    roads: Vec<(i32, i32, i32, i32)>,
}

impl Town {
    fn new(elements: Vec<ProcessedElement>) -> Self {
        Self {
            xzbbox: XZBBox::rect_from_min_max(0, 0, 200, 200).unwrap(),
            elements,
            buildings: Vec::new(),
            roads: Vec::new(),
        }
    }

    fn with_inputs<T>(&self, kiosks: bool, run: impl FnOnce(&StationInputs) -> T) -> T {
        let editor = editor_on(&self.xzbbox);
        let outlines = BridgeOutlineIndex::build(&[]);
        let bridges =
            BridgeStructureMap::build(&[], &editor, &HighwayConnectivityMap::new(), &outlines, 1.0);
        let none = CoordinateBitmap::new(&self.xzbbox);
        let mut footprints = CoordinateBitmap::new(&self.xzbbox);
        for &(x0, z0, x1, z1) in &self.buildings {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    footprints.set(x, z);
                }
            }
        }
        run(&StationInputs {
            editor: &editor,
            xzbbox: &self.xzbbox,
            bridges: &bridges,
            tunnel_footprint: &none,
            building_footprints: &footprints,
            road_mask: &none,
            rail_joins: &RailJoins::default(),
            scale: 1.0,
            timeout: None,
            underground: true,
            roofs: true,
            skips: &HashSet::new(),
            kiosks,
        })
    }

    fn carriageway(&self) -> FnvHashSet<Xz> {
        self.roads
            .iter()
            .flat_map(|&(x0, z0, x1, z1)| {
                (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z)))
            })
            .collect()
    }

    fn plan(&self) -> Vec<Kiosk> {
        let road = self.carriageway();
        self.with_inputs(true, |inputs| {
            plan(
                &self.elements,
                &entrance_nodes(&self.elements, 1.0, &FnvHashSet::default()),
                inputs,
                &Surroundings {
                    carriageway: &road,
                    keep_off: &|_, _| false,
                    hollow: &|_, _| false,
                },
            )
        })
    }

    fn index(&self, kiosks: bool) -> StationIndex {
        self.with_inputs(kiosks, |inputs| StationIndex::build(&self.elements, inputs))
    }
}

/// なかもず駅1番のように、屋根の南の端に入り口の点がある街。
fn roofed() -> Town {
    let mut town = Town::new(vec![
        way(7, &rect(100, 100, 104, 111), &[("building", "roof")]),
        node(1, 102, 111, ENTRANCE),
        node(2, 120, 120, &[("railway", "station"), ("name", "なかもず")]),
    ]);
    town.buildings.push((100, 100, 104, 111));
    town
}

#[test]
fn a_small_roof_becomes_a_canopy_open_at_the_entrance_end() {
    let kiosks = roofed().plan();
    assert_eq!(kiosks.len(), 1);
    let k = &kiosks[0];
    assert_eq!(k.style, Style::Canopy);
    assert_eq!(k.e, (0, -1), "入り口の点は南の端なので、北へ下りる");
    assert_eq!((k.half, k.len), (2, 12));
    assert_eq!(k.ways, vec![7]);
    assert_eq!(k.label, vec!["なかもず駅", "1番出口"]);
    assert_eq!(k.steps, STEPS);
}

#[test]
fn the_same_hut_from_another_source_is_replaced_too() {
    let mut town = roofed();
    town.elements.push(way(
        8,
        &rect(101, 101, 105, 111),
        &[("building", "yes"), ("source", "GSI")],
    ));
    town.buildings.push((101, 101, 105, 111));
    let mut ways = town.plan()[0].ways.clone();
    ways.sort_unstable();
    assert_eq!(ways, vec![7, 8]);
}

#[test]
fn an_entrance_inside_a_large_building_is_left_alone() {
    let mut town = Town::new(vec![
        way(7, &rect(80, 80, 120, 120), &[("building", "office")]),
        node(1, 100, 100, ENTRANCE),
    ]);
    town.buildings.push((80, 80, 120, 120));
    assert!(town.plan().is_empty());
}

#[test]
fn a_kiosk_without_an_outline_keeps_off_the_road_and_the_buildings() {
    let mut town = Town::new(vec![node(1, 100, 106, ENTRANCE)]);
    town.roads.push((0, 110, 200, 125));
    town.buildings.push((0, 80, 200, 101));
    let kiosks = town.plan();
    let road = town.carriageway();
    assert_eq!(kiosks.len(), 1);
    let k = &kiosks[0];
    assert_eq!(k.e.1, 0, "車道に沿って置く");
    for c in k.cells() {
        assert!(!road.contains(&c), "{c:?} は車道の上");
        assert!(c.1 > 101, "{c:?} は建物の中");
    }
}

#[test]
fn a_pavement_too_narrow_for_a_kiosk_gets_none() {
    let mut town = Town::new(vec![node(1, 100, 103, ENTRANCE)]);
    town.roads.push((0, 105, 200, 125));
    town.buildings.push((0, 80, 200, 101));
    assert!(town.plan().is_empty());
}

#[test]
fn only_lifts_beside_a_subway_entrance_get_a_tower() {
    let lift = |id, x, t: &[(&str, &str)]| {
        let mut all = vec![("highway", "elevator")];
        all.extend_from_slice(t);
        node(id, x, 100, &all)
    };
    let town = Town::new(vec![
        node(1, 20, 100, ENTRANCE),
        lift(2, 50, &[]),
        lift(3, 65, &[("level", "0;1")]),
        lift(4, 190, &[]),
    ]);
    let mut lifts: Vec<u64> = town
        .plan()
        .iter()
        .filter(|k| k.style == Style::Elevator)
        .map(|k| k.node)
        .collect();
    lifts.sort_unstable();
    assert_eq!(lifts, vec![2]);
}

#[test]
fn a_lift_opens_towards_the_clear_side() {
    let mut town = Town::new(vec![
        node(1, 60, 100, ENTRANCE),
        way(7, &rect(98, 98, 102, 102), &[("building", "yes")]),
        node(2, 100, 98, &[("highway", "elevator")]),
    ]);
    town.buildings.push((98, 98, 102, 102));
    town.buildings.push((80, 80, 120, 93));
    town.buildings.push((80, 80, 94, 120));
    town.buildings.push((80, 107, 120, 120));
    let kiosks = town.plan();
    let lift = kiosks.iter().find(|k| k.node == 2).unwrap();
    assert_eq!(lift.e, (-1, 0), "東だけが開けている");
}

#[test]
fn a_kiosk_over_reachable_platforms_opens_onto_their_stairs() {
    let mut town = roofed();
    town.elements.push(way(
        1000,
        &[(10, 60), (190, 60)],
        &[("railway", "subway"), ("tunnel", "yes")],
    ));
    town.elements.push(way(
        1001,
        &rect(70, 62, 140, 67),
        &[("railway", "platform"), ("location", "underground")],
    ));
    let index = town.index(true);
    let k = index.kiosk(1).unwrap();
    assert!(k.linked, "ホームまで階段がつながる");
    assert_eq!(k.steps, 0, "自分では掘らない");
    let mut editor = editor_on(&town.xzbbox);
    let mut voids = Vec::new();
    index.render(&mut editor, &mut voids, false);
    carve_voids(&mut editor, &voids);
    for j in 0..5 {
        for up in 1..=3 {
            let (x, z) = k.at(j, 0);
            assert!(
                editor
                    .get_block_absolute(x, k.street + up, z)
                    .is_none_or(|b| b == AIR),
                "正面から {j} マス目がふさがっている"
            );
        }
    }
}

#[test]
fn the_index_takes_over_the_hut_only_when_asked() {
    let town = roofed();
    let on = town.index(true);
    assert!(on.draws_building(7) && on.shelters(1));
    let off = town.index(false);
    assert!(!off.draws_building(7) && !off.shelters(1));
}

#[test]
fn every_style_leaves_a_way_in_and_walkable_stairs() {
    let xzbbox = XZBBox::rect_from_min_max(0, 0, 60, 60).unwrap();
    for style in [Style::Canopy, Style::Stone, Style::Glass] {
        for (half, len) in [(2, 7), (2, 9), (3, 12), (4, 18)] {
            for e in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let k = Kiosk {
                    node: 1,
                    style,
                    front: (30, 30),
                    e,
                    q: right_of(e),
                    half,
                    len,
                    street: 0,
                    steps: STEPS.min(len - 3),
                    linked: false,
                    lot: FnvHashSet::default(),
                    ways: Vec::new(),
                    label: Vec::new(),
                };
                let mut editor = editor_on(&xzbbox);
                let mut voids = Vec::new();
                render(&mut editor, &k, &mut voids, false);
                carve_voids(&mut editor, &voids);
                let open = |j: i32, up: i32| {
                    let (x, z) = k.at(j, 0);
                    editor.get_block_absolute(x, up, z).is_none_or(|b| b == AIR)
                };
                for j in -1..len - 1 {
                    // 踏み台のある型は、手前の1マスが半マス上がる。
                    let raised = i32::from(j < 0 && style == Style::Canopy);
                    let step = raised - j.clamp(0, k.steps + 1);
                    assert!(!open(j, step), "{style:?} {half}x{len} 段 {j} が無い");
                    for up in step + 1..=step + 3 {
                        assert!(open(j, up), "{style:?} {half}x{len} 段 {j} の頭がつかえる");
                    }
                }
            }
        }
    }
}

#[test]
fn the_japanese_mark_is_a_bundled_fictional_one() {
    let mark = crate::decals::region::SignRegion::Japan.metro_logo();
    assert_eq!(mark, "arnis_subway");
    assert!(crate::decals::pictograms::asset(mark).is_some());
}

#[test]
fn the_record_lists_what_was_built() {
    let dir = tempfile::tempdir().unwrap();
    save(&[], dir.path()).unwrap();
    assert!(!dir.path().join("subway_entrances.json").exists());
    save(&roofed().plan(), dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("subway_entrances.json")).unwrap();
    let list: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(list[0]["style"], "canopy");
    assert_eq!(list[0]["inward"], serde_json::json!([0, -1]));
    assert_eq!(list[0]["replaced_buildings"], serde_json::json!([7]));
}
