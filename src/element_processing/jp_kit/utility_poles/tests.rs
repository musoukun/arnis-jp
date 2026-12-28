use super::super::JpKit;
use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::element_processing::power::{generate_power, generate_power_nodes};
use crate::element_processing::structure_kit::rotate;
use crate::floodfill_cache::{CoordinateBitmap, FloodFillCache};
use std::path::PathBuf;
use std::sync::Arc;

const TOP: i32 = HEIGHT;
const WIRE: i32 = HEIGHT - WIRE_DROP;
const SIZE: i32 = 120;

fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    pairs.iter().map(own).collect()
}

fn node(id: u64, x: i32, z: i32, kind: Option<&str>) -> ProcessedNode {
    let tags = kind.map_or_else(HashMap::new, |k| tags(&[("power", k)]));
    ProcessedNode {
        id,
        tags: tags.into(),
        x,
        z,
    }
}

fn line(id: u64, nodes: &[ProcessedNode]) -> ProcessedElement {
    ProcessedElement::Way(ProcessedWay {
        id,
        nodes: nodes.to_vec(),
        tags: tags(&[("power", "minor_line")]),
    })
}

/// 平らな土地に、東西の道路（z = 40..46）と、渡された電柱・電線を建てる。
fn town(poles: &[ProcessedNode], lines: &[ProcessedElement], check: impl FnOnce(&WorldEditor)) {
    let xzbbox = XZBBox::rect_from_min_max(0, 0, SIZE, SIZE).unwrap();
    let llbbox = LLBBox::new(34.55, 135.50, 34.56, 135.51).unwrap();
    let mut editor = WorldEditor::new(PathBuf::from("/dev/null/unused"), &xzbbox, llbbox);
    editor.set_jp_kit(Arc::new(JpKit {
        scale: 1.0,
        poles: Poles::plan(lines),
        lifts: Vec::new(),
        towers: Default::default(),
    }));
    let mut road = RoadMaskBitmap::new(&xzbbox);
    for x in 0..=SIZE {
        for z in 40..=46 {
            road.set(x, z);
        }
    }
    for pole in poles {
        generate_power_nodes(&mut editor, pole, &road);
    }
    for line in lines {
        generate_power(
            &mut editor,
            line,
            &CoordinateBitmap::new(&xzbbox),
            &FloodFillCache::new(),
            &BridgeSurfaceMap::empty(),
            None,
        );
    }
    check(&editor);
}

fn is(editor: &WorldEditor, x: i32, y: i32, z: i32, blocks: &[Block]) -> bool {
    editor.check_for_block_absolute(x, y, z, Some(blocks), None)
}

fn wires(editor: &WorldEditor) -> Vec<Xz> {
    (0..=SIZE)
        .flat_map(|x| (0..=SIZE).map(move |z| (x, z)))
        .filter(|&(x, z)| is(editor, x, WIRE, z, &[CHAIN_X, CHAIN_Z]))
        .collect()
}

#[test]
fn a_pole_has_the_parts_of_the_model_on_the_road_side() {
    town(&[node(1, 30, 37, Some("pole"))], &[], |ed| {
        for y in 1..=TOP {
            assert!(is(ed, 30, y, 37, &[ANDESITE_WALL]), "柱の {y} 段目");
        }
        assert!(!is(ed, 30, TOP + 1, 37, &[ANDESITE_WALL]));
        assert!(is(ed, 30, TOP - 5, 38, &[ANDESITE_SLAB]));
        assert!(is(ed, 30, TOP - 6, 38, &[POLISHED_BASALT]));
        assert!(is(ed, 30, TOP - 7, 38, &[HOPPER]));
        assert!(is(ed, 30, TOP - 7, 39, &[OAK_FENCE_GATE]));
        // 引き下げ線は、腕の先のハーフブロックから下がる。
        assert!(is(ed, 30, TOP - 1, 39, &[POLISHED_ANDESITE_SLAB]));
        for y in TOP - 6..=TOP - 2 {
            assert!(is(ed, 30, y, 39, &[CHAIN_Y]), "引き下げ線の高さ {y}");
        }
        // 電線の無い電柱に、電線を受けるレバーは付けない。
        assert!(is(ed, 31, TOP - 1, 37, &[IRON_TRAPDOOR]));
        assert!(!is(ed, 31, WIRE, 37, &[LEVER]));
    });
}

#[test]
fn every_wire_ends_at_a_lever_under_the_arm() {
    let poles = [
        node(1, 20, 37, Some("pole")),
        node(2, 50, 37, Some("pole")),
        node(3, 80, 37, Some("pole")),
    ];
    town(&poles, &[line(10, &poles)], |ed| {
        for z in 36..=38 {
            for (x, lit) in [(19, false), (21, true), (49, true), (51, true), (79, true)] {
                assert_eq!(is(ed, x, WIRE, z, &[LEVER]), lit, "レバー ({x}, {z})");
                assert!(is(ed, x, WIRE + 1, z, &[IRON_TRAPDOOR]), "腕 ({x}, {z})");
            }
            let row: Vec<i32> = wires(ed).iter().filter(|w| w.1 == z).map(|w| w.0).collect();
            let expected: Vec<i32> = (22..=48).chain(52..=78).collect();
            assert_eq!(row, expected, "z = {z} の電線");
        }
        assert_eq!(wires(ed).len(), 3 * 54);
    });
}

#[test]
fn no_wire_runs_to_a_point_that_holds_nothing() {
    let nodes = [
        node(1, 5, 37, None),
        node(2, 20, 37, Some("pole")),
        node(3, 35, 37, None),
        node(4, 50, 37, Some("pole")),
        node(5, 90, 37, None),
    ];
    town(&nodes, &[line(10, &nodes)], |ed| {
        let xs: Vec<i32> = wires(ed).iter().map(|w| w.0).collect();
        assert_eq!((xs.iter().min(), xs.iter().max()), (Some(&22), Some(&48)));
    });
    let bare = [node(1, 5, 37, None), node(2, 90, 37, None)];
    town(
        &bare,
        &[line(10, &bare)],
        |ed| assert!(wires(ed).is_empty()),
    );
}

#[test]
fn a_corner_pole_holds_the_wires_of_both_streets() {
    let poles = [
        node(1, 20, 60, Some("pole")),
        node(2, 50, 60, Some("pole")),
        node(3, 50, 90, Some("pole")),
    ];
    town(&poles, &[line(10, &poles)], |ed| {
        for k in -1..=1 {
            assert!(is(ed, 49, WIRE, 60 + k, &[LEVER]));
            assert!(is(ed, 48, WIRE, 60 + k, &[CHAIN_X]));
            assert!(is(ed, 50 + k, WIRE, 61, &[LEVER]));
            assert!(is(ed, 50 + k, WIRE, 62, &[CHAIN_Z]));
        }
        // 変圧器は、空いている側のうち道路（北）のほう。
        assert!(is(ed, 50, TOP - 6, 59, &[POLISHED_BASALT]));
    });
}

fn floats(v: &Value) -> Vec<f64> {
    let Value::List(v) = v else {
        panic!("数の並びではない")
    };
    v.iter()
        .map(|f| match f {
            Value::Float(f) => f64::from(*f),
            Value::Double(d) => *d,
            _ => f64::NAN,
        })
        .collect()
}

/// 傾けた鎖の、両端の点。
fn slanted(editor: &WorldEditor) -> Vec<[[f64; 3]; 2]> {
    let ends = |e: HashMap<String, Value>| {
        let Value::Compound(t) = &e["transformation"] else {
            panic!()
        };
        let (pos, turn) = (floats(&e["Pos"]), floats(&t["left_rotation"]));
        let half = floats(&t["scale"])[2] / 2.0;
        [-half, half].map(|z| {
            let v = rotate([turn[0], turn[1], turn[2], turn[3]], [0.0, 0.0, z]);
            [0, 1, 2].map(|i| pos[i] + v[i])
        })
    };
    let all = editor.entities_of("minecraft:block_display");
    all.into_iter().map(ends).collect()
}

/// `from` から傾けた鎖をたどって、切れ目なく `to` に着くか。
fn follows(chains: &[[[f64; 3]; 2]], from: [f64; 3], to: [f64; 3]) -> bool {
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 0.01);
    let (mut at, mut left) = (from, chains.to_vec());
    while !near(at, to) {
        let Some(i) = left.iter().position(|c| near(c[0], at)) else {
            return false;
        };
        at = left.swap_remove(i)[1];
    }
    true
}

#[test]
fn slanted_wires_run_unbroken_from_lever_to_lever() {
    for (ex, ez) in [
        (60, 61),
        (60, 75),
        (60, 45),
        (60, 98),
        (35, 95),
        (5, 70),
        (90, 20),
    ] {
        let poles = [node(1, 20, 60, Some("pole")), node(2, ex, ez, Some("pole"))];
        town(&poles, &[line(10, &poles)], |ed| {
            assert!(wires(ed).is_empty(), "鎖のブロックは置かない");
            let chains = slanted(ed);
            let y = f64::from(WIRE) + 0.5;
            for k in -1..=1 {
                // レバーのマスの、電線の側の面。
                let face = |pole: &ProcessedNode, d: Xz| {
                    let at = |c: i32, d: i32, side: i32| {
                        f64::from(c + side * k) + 0.5 + 1.5 * f64::from(d)
                    };
                    [at(pole.x, d.0, d.1.abs()), y, at(pole.z, d.1, d.0.abs())]
                };
                let d = heading(&poles[0], &poles[1]);
                let (from, to) = (face(&poles[0], d), face(&poles[1], (-d.0, -d.1)));
                assert!(
                    follows(&chains, from, to),
                    "{k} 本目が切れている → ({ex}, {ez})"
                );
            }
        });
    }
}

#[test]
fn a_wire_bends_only_where_it_clears_something() {
    let slope: Vec<i32> = (0..30).map(|i| 12 + i / 6).collect();
    assert_eq!(bends(&slope), [0, 29]);
    let over_a_deck = [12, 13, 15, 17, 19, 19, 19, 17, 15, 13, 12];
    let at = bends(&over_a_deck);
    assert!(at.len() > 2 && at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
    assert_eq!((at[0], at[at.len() - 1]), (0, 10));
}

#[test]
fn poles_too_close_for_a_wire_get_none() {
    let poles = [node(1, 20, 60, Some("pole")), node(2, 23, 60, Some("pole"))];
    town(&poles, &[line(10, &poles)], |ed| {
        assert!(wires(ed).is_empty())
    });
}

#[test]
fn a_mapped_height_is_kept_within_reason() {
    let h = |v: &str| height(&tags(&[("height", v)]));
    assert_eq!(
        (h("12"), h("11.6 m"), h("4"), h("40"), h("?")),
        (12, 12, 10, 16, 14)
    );
}
