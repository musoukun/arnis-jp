use super::*;
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLBBox;
use std::path::PathBuf;

const PACK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/minecraft/datapack_extras/ov80/data/arnis/function/lift_jp"
);
const KINDS: [&str; 5] = [
    "item_display",
    "block_display",
    "text_display",
    "interaction",
    "marker",
];

/// データパックの関数を全部つなげた文。
fn pack() -> String {
    std::fs::read_dir(PACK)
        .unwrap()
        .map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap())
        .collect()
}

fn built(out: Xz, floors: Vec<i32>) -> Vec<Nbt> {
    let xzbbox = XZBBox::rect_from_min_max(0, 0, 40, 40).unwrap();
    let llbbox = LLBBox::new(34.55, 135.50, 34.56, 135.51).unwrap();
    let mut editor = WorldEditor::new(PathBuf::from("/dev/null/unused"), &xzbbox, llbbox);
    let car = LiftCar {
        number: 3,
        centre: (20.0, 20.5),
        out,
        floors,
    };
    car.render(&mut editor);
    KINDS
        .iter()
        .flat_map(|k| editor.entities_of(&format!("minecraft:{k}")))
        .collect()
}

fn tagged(nbt: &Nbt, tag: &str) -> bool {
    matches!(nbt.get("Tags"), Some(Value::List(t)) if t.contains(&Value::String(tag.into())))
}

fn numbers(nbt: &Nbt, key: &str) -> Vec<f64> {
    let Some(Value::List(v)) = nbt.get(key) else {
        panic!("{key} が無い")
    };
    v.iter()
        .map(|n| match n {
            Value::Double(d) => *d,
            Value::Float(f) => f64::from(*f),
            _ => panic!("{key} が数でない"),
        })
        .collect()
}

fn data(nbt: &Nbt) -> &Nbt {
    match nbt.get("data") {
        Some(Value::Compound(d)) => d,
        _ => panic!("data が無い"),
    }
}

fn riders(all: &[Nbt]) -> Vec<Nbt> {
    let root = all.iter().find(|e| tagged(e, "arnis.lift_car")).unwrap();
    let Some(Value::List(v)) = root.get("Passengers") else {
        panic!("かごの部品が無い")
    };
    v.iter()
        .map(|p| match p {
            Value::Compound(c) => c.clone(),
            _ => panic!("かごの部品が読めない"),
        })
        .collect()
}

/// 階の数だけ、扉・呼びボタン・かごの中のボタンが付く。
#[test]
fn every_floor_gets_doors_and_buttons() {
    let all = built((0, 1), vec![1, 9, 14]);
    let count = |tag: &str| all.iter().filter(|e| tagged(e, tag)).count();
    assert_eq!(count("arnis.lift_car"), 1);
    assert_eq!(count("arnis.lift_floor"), 3);
    assert_eq!(
        count("arnis.lift_inside"),
        4,
        "「開」と、1階から3階のボタン"
    );
    assert_eq!(count("arnis.lift_button"), 4 + 3);
    let lamps = riders(&all)
        .iter()
        .filter(|e| tagged(e, "arnis.lift_lamp"))
        .count();
    assert_eq!((lamps, count("arnis.lift_lamp")), (3, 3));
    let floors: Vec<f64> = all
        .iter()
        .filter(|e| tagged(e, "arnis.lift_floor"))
        .map(|e| numbers(e, "Pos")[1])
        .collect();
    for y in [1.0, 9.0, 14.0] {
        assert!(floors.contains(&y), "{y}: {floors:?}");
    }
}

/// どの部品も、どのエレベーターの物かを持っていて、データパックが読み込む前の札が付いている。
#[test]
fn every_part_knows_its_lift() {
    let all = built((0, 1), vec![1, 9]);
    for part in all.iter().chain(&riders(&all)) {
        assert!(tagged(part, "arnis.lift_new"));
        assert_eq!(data(part).get("lift"), Some(&Value::Int(3)));
    }
}

/// 扉から外へ向いて、呼びボタンは左、口の外にある。向きが変わっても同じ。
#[test]
fn the_call_button_stays_on_the_left_of_the_door() {
    for out in [(0, 1), (-1, 0), (0, -1), (1, 0)] {
        let all = built(out, vec![1, 9]);
        let call = all
            .iter()
            .find(|e| tagged(e, "arnis.lift_button") && !tagged(e, "arnis.lift_inside"))
            .unwrap();
        let p = numbers(call, "Pos");
        let (dx, dz) = (p[0] - 20.0, p[2] - 20.5);
        let (ox, oz) = (f64::from(out.0), f64::from(out.1));
        assert!((dx * ox + dz * oz - 2.55).abs() < 1e-6, "{out:?}: 外へ");
        assert!((dx * oz - dz * ox - 1.5).abs() < 1e-6, "{out:?}: 左へ");
        let root = all.iter().find(|e| tagged(e, "arnis.lift_car")).unwrap();
        assert_eq!(tagged(root, "arnis.lift_ns"), out.0 == 0);
        // Minecraft の向き: 0 が南、90 が西。
        let yaw = numbers(root, "Rotation")[0].to_radians();
        assert!((-yaw.sin() - ox).abs() < 1e-6 && (yaw.cos() - oz).abs() < 1e-6);
    }
}

/// かごの部品は、縦穴の幅4・奥行き3からはみ出さない。
#[test]
fn the_car_fits_its_shaft() {
    for part in riders(&built((0, 1), vec![1, 9])) {
        if part.get("id") != Some(&Value::String("minecraft:block_display".into())) {
            continue;
        }
        let Some(Value::Compound(t)) = part.get("transformation") else {
            panic!("大きさが無い")
        };
        let (from, size) = (numbers(t, "translation"), numbers(t, "scale"));
        for (axis, half) in [(0, 2.0), (2, 1.5)] {
            assert!(from[axis] >= -half - 1e-6 && from[axis] + size[axis] <= half + 1e-6);
        }
        assert!(from[1] >= SEAT - 0.11 && from[1] + size[1] <= SEAT + 3.01);
    }
}

/// データパックの札と、床までの高さが、こちらと同じ。
#[test]
fn the_data_pack_agrees_on_tags_and_the_seat() {
    let pack = pack();
    for tag in [
        "lift_new",
        "lift_car",
        "lift_ns",
        "lift_ew",
        "lift_button",
        "lift_inside",
        "lift_floor",
        "lift_leaf",
        "lift_lamp",
        "lift_sign",
    ] {
        assert!(pack.contains(&format!("tag=arnis.{tag}")), "{tag}");
    }
    for height in [format!("~-{SEAT}"), format!("~{SEAT}")] {
        assert!(pack.contains(&height), "{height}");
    }
    let scaled = (SEAT * 10_000.0).round() as i32;
    assert!(pack.contains(&format!("#l_y arnis {scaled}")));
}
