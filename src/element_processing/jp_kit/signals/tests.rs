use super::*;
use crate::block_definitions::COBBLESTONE_WALL;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use crate::world_editor::WorldEditor;
use std::path::PathBuf;

const WEST: (f64, f64) = (-1.0, 0.0);
const NORTH: (f64, f64) = (0.0, -1.0);

fn head(facing: (f64, f64), group: char, kind: Kind) -> Head {
    Head {
        facing,
        group,
        kind,
    }
}

fn pole(heads: Vec<Head>, mast: Option<((i32, i32), Head)>) -> Pole {
    Pole {
        x: 20,
        z: 20,
        top: 4,
        heads,
        mast,
    }
}

/// 部品1つ: 種類の札、位置、ブロック。
struct Part {
    tags: Vec<String>,
    at: (f64, f64, f64),
    block: String,
    size: f64,
}

fn built(pole: &Pole, cycling: bool, check: impl FnOnce(&WorldEditor, Vec<Part>, usize)) {
    let xzbbox = XZBBox::rect_from_min_max(0, 0, 60, 60).unwrap();
    let llbbox = LLBBox::new(34.55, 135.50, 34.56, 135.51).unwrap();
    let mut editor = WorldEditor::new(PathBuf::from("/dev/null/unused"), &xzbbox, llbbox);
    let mut builder = Builder {
        editor: &mut editor,
        seed_base: 0,
        parts: 0,
        cycling,
    };
    build(&mut builder, pole, 0, 1.0);
    let parts = editor
        .entities_of("minecraft:block_display")
        .iter()
        .map(|e| {
            let Some(Value::List(pos)) = e.get("Pos") else {
                panic!("位置が無い")
            };
            let num = |v: &Value| v.as_f64().unwrap();
            let Some(Value::Compound(state)) = e.get("block_state") else {
                panic!("ブロックが無い")
            };
            let Some(Value::Compound(shape)) = e.get("transformation") else {
                panic!("形が無い")
            };
            let Some(Value::List(scale)) = shape.get("scale") else {
                panic!("大きさが無い")
            };
            Part {
                tags: match e.get("Tags") {
                    Some(Value::List(t)) => {
                        t.iter().map(|v| v.as_str().unwrap().to_string()).collect()
                    }
                    _ => Vec::new(),
                },
                at: (num(&pos[0]), num(&pos[1]), num(&pos[2])),
                block: state["Name"].as_str().unwrap().to_string(),
                size: num(&scale[0]),
            }
        })
        .collect();
    let buttons = editor.entities_of("minecraft:interaction").len();
    check(&editor, parts, buttons);
}

fn tagged<'p>(parts: &'p [Part], tag: &str) -> Vec<&'p Part> {
    parts
        .iter()
        .filter(|p| p.tags.iter().any(|t| t == tag))
        .collect()
}

#[test]
fn the_three_lamps_read_green_amber_red_from_the_drivers_left() {
    // 灯器は西を向く。東へ走る車から見て、左は北（z が小さい側）。
    let car = head(WEST, 'a', Kind::Car);
    built(
        &pole(vec![car], Some(((20, 23), car))),
        true,
        |_, parts, _| {
            let z = |tag: &str| tagged(&parts, tag)[0].at.2;
            assert!(z("arnis.jp_g") < z("arnis.jp_y") && z("arnis.jp_y") < z("arnis.jp_r"));
            let lit: Vec<&Part> = parts
                .iter()
                .filter(|p| p.block == "minecraft:lime_concrete")
                .collect();
            assert_eq!(lit.len(), 3, "a の道は青から始まる");
            assert!(parts.iter().all(|p| p.block != "minecraft:red_concrete"));
        },
    );
}

#[test]
fn a_head_on_the_arm_is_not_repeated_on_the_post() {
    let car = head(WEST, 'a', Kind::Car);
    let boxes = |parts: &[Part]| parts.iter().filter(|p| p.size > 1.2).count();
    built(
        &pole(vec![car], Some(((20, 23), car))),
        true,
        |editor, parts, _| {
            assert_eq!(boxes(&parts), 1);
            // 柱は腕の上に1段出る。
            let row = arm_row(1.0);
            assert!(editor.check_for_block_absolute(20, row, 20, Some(&[SMOOTH_STONE]), None));
            assert!(editor.check_for_block_absolute(
                20,
                row + 1,
                20,
                Some(&[COBBLESTONE_WALL]),
                None
            ));
        },
    );
    let other = head(NORTH, 'b', Kind::Car);
    built(
        &pole(vec![car, other], Some(((20, 23), car))),
        true,
        |_, parts, _| {
            assert_eq!(boxes(&parts), 2);
        },
    );
}

#[test]
fn only_a_crossing_the_data_pack_runs_gets_a_button() {
    let walkers = pole(vec![head(NORTH, 'a', Kind::Pedestrian)], None);
    built(&walkers, true, |_, parts, buttons| {
        assert_eq!(buttons, 1);
        assert_eq!(
            tagged(&parts, "arnis.jp_pa").len(),
            6,
            "2灯と、人の形が2つずつ"
        );
        let y = |tag: &str| tagged(&parts, tag)[0].at.1;
        assert!(y("arnis.jp_r") > y("arnis.jp_g"), "赤が上");
    });
    built(&walkers, false, |_, parts, buttons| {
        assert_eq!(buttons, 0);
        assert!(parts.iter().all(|p| p.tags.is_empty()));
    });
    let car = pole(vec![head(WEST, 'a', Kind::Car)], None);
    built(&car, true, |_, _, buttons| assert_eq!(buttons, 0));
}

#[test]
fn a_car_head_clears_a_lorry() {
    // 腕の段の真ん中から灯器の半分を引いた下端が、立つ面から 4.5 m 以上。
    for scale in [1.0, 1.3, 1.4] {
        let bottom = f64::from(arm_row(scale)) - 0.5 - CAR_BOX.1 * scale / 2.0;
        assert!(bottom >= 4.5 * scale, "倍率 {scale}: {bottom}");
    }
}

/// データパックが探す札と、灯器に付ける札がそろっている。
#[test]
fn the_data_pack_knows_every_tag() {
    let show = include_str!(
        "../../../../assets/minecraft/datapack_extras/data/arnis/function/traffic_jp/show.mcfunction"
    );
    let push = include_str!(
        "../../../../assets/minecraft/datapack_extras/data/arnis/function/traffic_jp/push.mcfunction"
    );
    for lamp in [Lamp::Green, Lamp::Amber, Lamp::Red] {
        assert!(show.contains(lamp.tag()));
    }
    for group in ['a', 'b'] {
        assert!(show.contains(&format!("tag=arnis.jp_{group},")));
        assert!(show.contains(&format!("tag=arnis.jp_p{group},")));
        assert!(push.contains(&format!("arnis.jp_push_{group}")));
    }
}
