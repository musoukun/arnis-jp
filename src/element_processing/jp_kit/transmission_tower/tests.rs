use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use std::path::PathBuf;
use std::sync::Arc;

const CHAINS: &[Block] = &[CHAIN_X, CHAIN_Z];

fn field(check: impl FnOnce(&mut WorldEditor)) {
    let xzbbox = XZBBox::rect_from_min_max(0, 0, 200, 200).unwrap();
    let llbbox = LLBBox::new(34.57, 135.50, 34.58, 135.51).unwrap();
    let mut editor = WorldEditor::new(PathBuf::from("/dev/null/unused"), &xzbbox, llbbox);
    check(&mut editor);
}

fn node(id: u64, x: i32, z: i32, power: Option<&str>) -> ProcessedNode {
    let tags = power.map(|p| ("power".to_string(), p.to_string()));
    ProcessedNode {
        id,
        tags: tags.into_iter().collect(),
        x,
        z,
    }
}

fn line(nodes: Vec<ProcessedNode>) -> ProcessedWay {
    ProcessedWay {
        id: 100,
        nodes,
        tags: [("power".to_string(), "line".to_string())].into(),
    }
}

fn is(editor: &WorldEditor, (x, y, z): (i32, i32, i32), blocks: &[Block]) -> bool {
    editor.check_for_block_absolute(x, y, z, Some(blocks), None)
}

/// 線を計画し、鉄塔を建てて、電線を張る。
fn build(editor: &mut WorldEditor, way: &ProcessedWay) -> Towers {
    let towers = Towers::plan(&[ProcessedElement::Way(way.clone())]);
    for n in way.nodes.iter().filter(|n| is_tower(n)) {
        place(editor, n.x, n.z, towers.arms(n.id));
    }
    assert!(towers.string_line(editor, way, &BridgeSurfaceMap::empty()));
    towers
}

#[test]
fn every_row_of_a_tier_is_drawn_from_leg_to_middle() {
    let mut top = 0;
    for tier in &TIERS {
        assert_eq!(tier.base, top, "段の間に、柱の無い行は無い");
        top += tier.legs;
        for row in tier.rows {
            assert_eq!(row.len() as i32, tier.half, "{row}");
        }
    }
    // 柱の上に、支えの棒とてっぺんが1マスずつ。
    assert_eq!(top, PEAK - 1);
}

#[test]
fn legs_step_in_towards_the_top() {
    field(|editor| {
        place(editor, 50, 50, Arms::AlongX);
        for tier in &TIERS {
            for row in 0..tier.legs {
                for (sx, sz) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                    let leg = (
                        50 + sx * tier.half,
                        1 + tier.base + row,
                        50 + sz * tier.half,
                    );
                    assert!(is(editor, leg, &[ANDESITE_WALL]), "柱が無い: {leg:?}");
                }
            }
        }
        assert!(is(editor, (50, 1 + PEAK, 50), &[SMOOTH_STONE_SLAB]));
    });
}

#[test]
fn the_arms_stand_across_the_line() {
    let arms = |to: (i32, i32)| {
        let way = line(vec![
            node(1, 100, 100, Some("tower")),
            node(2, to.0, to.1, Some("tower")),
        ]);
        Towers::plan(&[ProcessedElement::Way(way)]).arms(1)
    };
    assert_eq!(arms((180, 110)), Arms::AlongZ);
    assert_eq!(arms((20, 90)), Arms::AlongZ);
    assert_eq!(arms((110, 20)), Arms::AlongX);
    assert_eq!(arms((90, 180)), Arms::AlongX);
}

#[test]
fn six_wires_leave_the_insulators_of_both_towers() {
    // まっすぐな線と、2本目の鉄塔で直角に近く曲がる線。
    let bends = [(180, 100), (110, 180)];
    for bend in bends {
        field(|editor| {
            let way = line(vec![
                node(1, 20, 100, Some("tower")),
                node(2, 100, 100, Some("tower")),
                node(3, bend.0, bend.1, Some("tower")),
            ]);
            let towers = build(editor, &way);
            for n in &way.nodes {
                for (tip, row) in ARMS {
                    for side in [-tip, tip] {
                        let (dx, dz) = towers.arms(n.id).offset(side, 0);
                        let (x, y, z) = (n.x + dx, 1 + row - 1, n.z + dz);
                        assert!(is(editor, (x, y, z), &[NETHER_BRICK_FENCE]));
                        assert!(is(editor, (x, y - 1, z), CHAINS), "電線が無い: {x} {y} {z}");
                    }
                }
            }
        });
    }
}

#[test]
fn wires_do_not_cross_between_towers_that_face_differently() {
    let way = line(vec![
        node(1, 20, 100, Some("tower")),
        node(2, 90, 100, Some("tower")),
        node(3, 130, 170, Some("tower")),
    ]);
    let towers = Towers::plan(&[ProcessedElement::Way(way.clone())]);
    field(|editor| {
        for pair in way.nodes.windows(2) {
            let heading = span(&pair[0], &pair[1]);
            for n in pair {
                let ends = towers.wire_ends(editor, n, heading);
                let right = |(x, _, z): (i32, i32, i32)| {
                    heading.0 * f64::from(z - n.z) - heading.1 * f64::from(x - n.x)
                };
                assert!(ends[..3].iter().all(|&e| right(e) > 0.0), "{ends:?}");
                assert!(ends[3..].iter().all(|&e| right(e) < 0.0), "{ends:?}");
            }
        }
    });
}

#[test]
fn a_line_cut_at_the_edge_keeps_its_height() {
    field(|editor| {
        let way = line(vec![node(1, 0, 100, None), node(2, 90, 100, Some("tower"))]);
        build(editor, &way);
        for (tip, row) in ARMS {
            assert!(is(editor, (0, row - 1, 100 + tip), CHAINS));
        }
    });
}

#[test]
fn a_line_without_a_tower_is_left_to_upstream() {
    field(|editor| {
        let way = line(vec![
            node(1, 0, 9, Some("pole")),
            node(2, 90, 9, Some("pole")),
        ]);
        let towers = Towers::plan(&[ProcessedElement::Way(way.clone())]);
        assert!(!towers.string_line(editor, &way, &BridgeSurfaceMap::empty()));
    });
}

#[test]
fn downhill_legs_reach_the_ground() {
    field(|editor| {
        // x に2マス進むごとに1マス上がる坂。
        let heights: Vec<Vec<f32>> = (0..201)
            .map(|_| (0..201).map(|x| (x / 2) as f32).collect())
            .collect();
        editor.set_ground(Arc::new(crate::ground::Ground::new_elevation_test(
            heights, 201, 201,
        )));
        place(editor, 100, 100, Arms::AlongX);
        let (foot, low) = (
            editor.get_ground_level(100, 100),
            editor.get_ground_level(95, 95),
        );
        assert!(low < foot);
        for y in low + 1..=foot + 1 {
            assert!(is(editor, (95, y, 95), &[ANDESITE_WALL]), "柱が浮く: y={y}");
        }
    });
}
