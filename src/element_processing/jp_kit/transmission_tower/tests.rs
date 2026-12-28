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

fn plan(editor: &WorldEditor, way: &ProcessedWay, around: &[ProcessedWay]) -> Towers {
    let elements: Vec<ProcessedElement> = std::iter::once(way)
        .chain(around)
        .cloned()
        .map(ProcessedElement::Way)
        .collect();
    Towers::plan(&elements, editor, 1.0, None)
}

/// x が `x0..=x1` で、線をまたいで建つ、高さ `height` の平らな屋根の建物。
fn block(x0: i32, x1: i32, height: i32) -> ProcessedWay {
    let corners = [(x0, 80), (x1, 80), (x1, 120), (x0, 120), (x0, 80)];
    let nodes = corners.iter().zip([11, 12, 13, 14, 11]);
    ProcessedWay {
        id: 200,
        nodes: nodes.map(|(&(x, z), id)| node(id, x, z, None)).collect(),
        tags: [
            ("building", "commercial".to_string()),
            ("height", height.to_string()),
            ("roof:shape", "flat".to_string()),
        ]
        .map(|(k, v)| (k.to_string(), v))
        .into(),
    }
}

/// 鉄塔2本の間を x の向きに進む線。
fn straight(second: &str) -> ProcessedWay {
    line(vec![
        node(1, 20, 100, Some("tower")),
        node(2, 180, 100, Some(second)),
    ])
}

/// 電線のいちばん低い所の高さ。x が `x0..=x1` の間。
fn lowest_wire(editor: &WorldEditor, x0: i32, x1: i32) -> i32 {
    (1..120)
        .find(|&y| (x0..=x1).any(|x| (90..=110).any(|z| is(editor, (x, y, z), &[CHAIN_X]))))
        .unwrap()
}

/// 線を計画し、鉄塔を建てて、電線を張る。
fn build(editor: &mut WorldEditor, way: &ProcessedWay) -> Towers {
    build_among(editor, way, &[])
}

/// 建物 `around` のある所で、[`build`] をする。
fn build_among(editor: &mut WorldEditor, way: &ProcessedWay, around: &[ProcessedWay]) -> Towers {
    let towers = plan(editor, way, around);
    for n in way.nodes.iter().filter(|n| is_tower(n)) {
        towers.place(editor, n);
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
        place(editor, 50, 50, Arms::AlongX, 0);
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
        Towers::plan_arms(&[ProcessedElement::Way(way)])[&1]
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
    field(|editor| {
        let towers = plan(editor, &way, &[]);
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
        let towers = plan(editor, &way, &[]);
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
        place(editor, 100, 100, Arms::AlongX, 0);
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

#[test]
fn only_the_tower_near_a_tall_building_is_raised() {
    let (way, tall) = (straight("tower"), block(140, 165, 40));
    field(|editor| {
        let towers = build_among(editor, &way, &[tall]);
        assert_eq!(towers.lift(&way.nodes[0]), 0);
        assert!(towers.lift(&way.nodes[1]) > 0);
        assert!(lowest_wire(editor, 140, 165) >= 40 + ROOF_CLEARANCE);
    });
}

#[test]
fn a_tall_building_midway_raises_both_towers() {
    let (way, tall) = (straight("tower"), block(90, 110, 40));
    field(|editor| {
        let towers = build_among(editor, &way, &[tall]);
        let lifts = [0, 1].map(|n| towers.lift(&way.nodes[n]));
        assert!(lifts[0] > 0 && lifts[0] == lifts[1], "{lifts:?}");
        assert!(lowest_wire(editor, 90, 110) >= 40 + ROOF_CLEARANCE);
    });
}

#[test]
fn a_building_the_wires_already_clear_raises_nothing() {
    // 低い家と、線から離れた高い建物。
    let house = block(90, 110, 8);
    let mut aside = block(90, 110, 60);
    aside.nodes.iter_mut().for_each(|n| n.z += 60);
    field(|editor| {
        let towers = plan(editor, &straight("tower"), &[house, aside]);
        assert!(towers.sections.is_empty(), "{:?}", towers.sections);
    });
}

#[test]
fn a_building_beyond_the_tallest_tower_raises_nothing() {
    field(|editor| {
        let towers = plan(editor, &straight("tower"), &[block(90, 110, 200)]);
        assert!(towers.sections.is_empty(), "{:?}", towers.sections);
    });
}

#[test]
fn a_span_to_a_pole_is_left_to_the_poles() {
    let mut way = straight("tower");
    way.nodes.push(node(3, 180, 150, Some("pole")));
    field(|editor| {
        // 電柱につながる区間の建物では、鉄塔は高くならない。
        let mut beside = block(170, 190, 60);
        beside.nodes.iter_mut().for_each(|n| n.z += 50);
        let towers = plan(editor, &way, &[beside]);
        assert!(towers.sections.is_empty(), "{:?}", towers.sections);
        let spans: Vec<(u64, u64)> = tower_spans(&way)
            .iter()
            .map(|(a, b)| (a.id, b.id))
            .collect();
        assert_eq!(spans, [(1, 2)]);
        let (tower, pole) = (&way.nodes[1], &way.nodes[2]);
        let (height, spread) = towers.mount(tower, pole).unwrap();
        // いちばん下の腕の、碍子のすぐ下。
        assert_eq!(height, 1 + ARMS[0].1 - 2);
        assert!(spread == 0 || spread == ARMS[0].0);
        assert!(towers.mount(pole, tower).is_none());
    });
}

#[test]
fn a_raised_tower_stands_on_the_ground() {
    for sections in 1..=MAX_SECTIONS {
        field(|editor| {
            place(editor, 100, 100, Arms::AlongX, sections);
            let lift = lift_of(sections);
            // 地面から、継ぎ足した段といちばん下の段の柱が続く。
            let mut y = 1;
            let below: Vec<(i32, i32)> = extensions(sections).collect();
            for (half, legs) in below
                .into_iter()
                .rev()
                .chain([(TIERS[0].half, TIERS[0].legs)])
            {
                for _ in 0..legs {
                    for (sx, sz) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                        let leg = (100 + sx * half, y, 100 + sz * half);
                        assert!(is(editor, leg, &[ANDESITE_WALL]), "柱が無い: {leg:?}");
                    }
                    y += 1;
                }
            }
            assert_eq!(y, 1 + lift + TIERS[0].legs);
            let peak = (100, 1 + lift + PEAK, 100);
            assert!(is(editor, peak, &[SMOOTH_STONE_SLAB]));
        });
    }
}

#[test]
fn a_dip_between_two_steps_is_filled() {
    let mut heights = vec![0, 0, 1, 0, 2, 2];
    smooth(&mut heights);
    assert_eq!(heights, [0, 0, 1, 1, 2, 2]);
    // 45度より急な線は、端を動かさずに、間だけを上げる。
    let mut heights = vec![0, 3, 6, 9];
    smooth(&mut heights);
    assert_eq!(heights, [0, 7, 8, 9]);
}

#[test]
fn a_steep_wire_has_no_gaps() {
    let (way, tall) = (straight("tower"), block(150, 175, 60));
    field(|editor| {
        let towers = build_among(editor, &way, &[tall]);
        assert!(towers.lift(&way.nodes[1]) > 20);
        let (tip, row) = ARMS[2];
        let mut y = row - 1;
        for x in 21..180 {
            let at = |y: i32| is(editor, (x, y, 100 + tip), &[CHAIN_X]);
            let next = (y - 3..=y + 3).find(|&y| at(y)).expect("電線が途切れる");
            for between in y.min(next) + 1..y.max(next) {
                assert!(is(editor, (x, between, 100 + tip), &[CHAIN_Y]), "x={x}");
            }
            y = next;
        }
    });
}
