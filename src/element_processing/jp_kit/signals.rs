//! arnis-jp: 日本の信号機。柱から道路の上へ腕を伸ばし、横型の3灯（左から青・黄・赤）を付ける。
//! 歩行者用は縦の2灯で、柱には押しボタンの箱が付く。
//!
//! 柱と腕の形、ボタンで切り替わる動きは、動画「歩行者用信号機が作れる簡単コマンド」
//! （<https://www.youtube.com/shorts/GDcSrOGnFDg>）を手本にした。灯器の大きさは日本の規格に合わせる。
//! リソースパックは要らない。灯は小さくしたバニラのブロック（block_display）で、道路の向きに回せる。
//!
//! どの柱に何が付くか（[`Pole`]）は upstream の `traffic_lights.rs` が決める。
//! 灯の切り替えはデータパックの `traffic_jp` が、upstream の信号の時計（`#tl`）に合わせて行う。

use crate::block_definitions::{COBBLESTONE_WALL, SMOOTH_STONE};
use crate::element_processing::traffic_lights::{Builder, Head, Kind, Pole};
use fastnbt::Value;
use std::collections::HashMap;

/// 車用の灯器の幅・高さ・奥行き（m）。日本の規格の 1,250 × 450 mm。
const CAR_BOX: (f64, f64, f64) = (1.25, 0.45, 0.22);
/// 車用の1灯の直径（m）と、となりの灯との間隔。
const CAR_LENS: f64 = 0.33;
const CAR_PITCH: f64 = 0.39;
/// 車用の灯器の下の空き（m）。
const CAR_CLEARANCE: f64 = 4.7;
/// 歩行者用の灯器の幅・高さ・奥行き（m）。日本の規格の 380 × 700 mm。
const WALK_BOX: (f64, f64, f64) = (0.38, 0.70, 0.22);
const WALK_LENS: f64 = 0.29;
const WALK_PITCH: f64 = 0.33;
/// 歩行者用の灯器の下の空き（m）。
const WALK_CLEARANCE: f64 = 2.7;
/// 自転車用は、車用を小さくした横型。
const BIKE_SIZE: f64 = 0.6;
/// 押しボタンの箱の幅・高さ・奥行き（m）と、真ん中の高さ。
const BUTTON_BOX: (f64, f64, f64) = (0.24, 0.36, 0.14);
const BUTTON_HEIGHT: f64 = 1.1;
/// 塀の柱の、真ん中から面まで。
const POST_HALF: f64 = 0.25;
/// 腕の太さ。
const ARM_SIDE: f64 = 0.3;

const HOUSING: &str = "minecraft:black_concrete";
const UNLIT: &str = "minecraft:gray_concrete";
/// 灯っている灯と、消えている灯の明るさ（空, ブロック）。
const LIT: (i32, i32) = (15, 15);
const DARK: (i32, i32) = (10, 0);

type Size = (f64, f64, f64);

/// 灯の色。データパックの `traffic_jp/show` と同じ札（タグ）を使う。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lamp {
    Green,
    Amber,
    Red,
}

impl Lamp {
    fn tag(self) -> &'static str {
        match self {
            Lamp::Green => "arnis.jp_g",
            Lamp::Amber => "arnis.jp_y",
            Lamp::Red => "arnis.jp_r",
        }
    }

    fn block(self) -> &'static str {
        match self {
            Lamp::Green => "minecraft:lime_concrete",
            Lamp::Amber => "minecraft:yellow_concrete",
            Lamp::Red => "minecraft:red_concrete",
        }
    }
}

/// 向いている側から見て右へ、水平に `by` 進んだ点。
fn shifted(at: (f64, f64), facing: (f64, f64), by: f64) -> (f64, f64) {
    (at.0 + facing.1 * by, at.1 - facing.0 * by)
}

/// 腕と車用の灯器が付く段（柱の立つ面から数えて）。
pub(super) fn arm_row(scale: f64) -> i32 {
    ((CAR_CLEARANCE * scale).round() as i32 + 1).max(4)
}

/// 車用の灯器を柱に直接付ける向き。腕に付いた分は除く。
fn on_post(pole: &Pole) -> Vec<Head> {
    let hung = pole.mast.map(|(_, h)| h);
    let same = |a: &Head, b: &Head| {
        a.kind == b.kind
            && a.group == b.group
            && a.facing.0 * b.facing.0 + a.facing.1 * b.facing.1 > 0.9
    };
    pole.heads
        .iter()
        .filter(|h| h.kind != Kind::Pedestrian && !hung.as_ref().is_some_and(|m| same(h, m)))
        .copied()
        .collect()
}

/// 柱1本と、それに付く灯器・ボタン。`base` は柱が立つ面の高さ。
/// `builder.cycling` が無いとき（データパック無し）は、始まりの色のまま動かず、ボタンも付けない。
pub(in crate::element_processing) fn build(
    builder: &mut Builder<'_, '_>,
    pole: &Pole,
    base: i32,
    scale: f64,
) {
    let (x, z) = (pole.x, pole.z);
    let centre = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let ground = f64::from(base + 1);
    let cars = on_post(pole);
    let walkers: Vec<Head> = pole
        .heads
        .iter()
        .filter(|h| h.kind == Kind::Pedestrian)
        .copied()
        .collect();

    // 歩行者用だけの柱は低く、車用が付く柱は腕の段まで。
    let row = if cars.is_empty() && pole.mast.is_none() {
        ((WALK_CLEARANCE + WALK_BOX.1) * scale).ceil() as i32 + 1
    } else {
        arm_row(scale)
    };
    let armed = !cars.is_empty() || pole.mast.is_some();
    for y in base + 1..=base + row + i32::from(armed) {
        let block = if armed && y == base + row {
            SMOOTH_STONE
        } else {
            COBBLESTONE_WALL
        };
        builder
            .editor
            .set_block_absolute(block, x, y, z, None, None);
    }
    let row_middle = f64::from(base + row) + 0.5;

    if let Some((end, head)) = pole.mast {
        let end = (f64::from(end.0) + 0.5, f64::from(end.1) + 0.5);
        arm(builder, centre, end, row_middle);
        let back = forward(end, head.facing, ARM_SIDE / 2.0);
        car_head(builder, back, row_middle, head, scale);
    }
    // 向きの違う灯器が柱の角でぶつからないように、1台ごとに下げる。
    let first = i32::from(pole.mast.is_some());
    for (i, head) in cars.iter().enumerate() {
        let drop = f64::from(first + i as i32) * (CAR_BOX.1 + 0.1) * scale;
        let half = if drop < 0.5 { 0.5 } else { POST_HALF };
        let back = forward(centre, head.facing, half);
        car_head(builder, back, row_middle - drop, *head, scale);
    }
    for head in &walkers {
        let back = forward(centre, head.facing, POST_HALF);
        let y = ground + (WALK_CLEARANCE + WALK_BOX.1 / 2.0) * scale;
        walk_head(builder, back, y, *head, scale);
    }
    if builder.cycling && !walkers.is_empty() {
        button(builder, centre, ground, &walkers, scale);
    }
}

fn forward(at: (f64, f64), facing: (f64, f64), by: f64) -> (f64, f64) {
    (at.0 + facing.0 * by, at.1 + facing.1 * by)
}

/// 柱から灯器の後ろまでの、まっすぐな腕。
fn arm(builder: &mut Builder<'_, '_>, from: (f64, f64), to: (f64, f64), y: f64) {
    let (dx, dz) = (to.0 - from.0, to.1 - from.1);
    let len = dx.hypot(dz);
    if len < 0.5 {
        return;
    }
    let side = ARM_SIDE as f32;
    builder.part(
        (from.0, y, from.1),
        (dx / len, dz / len),
        0.0,
        len / 2.0,
        (side, side, len as f32),
        "minecraft:smooth_stone",
        Vec::new(),
        None,
    );
}

/// 灯器の箱。後ろの面の真ん中が `back`。返すのは、前の面の真ん中。
fn housing(
    builder: &mut Builder<'_, '_>,
    back: (f64, f64),
    y: f64,
    facing: (f64, f64),
    size: Size,
    block: &str,
) -> (f64, f64) {
    builder.part(
        (back.0, y, back.1),
        facing,
        0.0,
        size.2 / 2.0,
        (size.0 as f32, size.1 as f32, size.2 as f32),
        block,
        Vec::new(),
        None,
    );
    forward(back, facing, size.2)
}

/// 前の面に重ねる薄い板。`lamp` があれば、灯っているかで色と明るさが変わる。
#[allow(clippy::too_many_arguments)]
fn plate(
    builder: &mut Builder<'_, '_>,
    face: (f64, f64),
    y: f64,
    head: Head,
    size: (f64, f64),
    out: f64,
    lamp: Lamp,
    lit_block: &str,
    dark_block: &str,
    extra: Option<&str>,
) {
    let lit = shows_at_start(head) == lamp;
    let tags = if builder.cycling {
        let group = match head.kind {
            Kind::Pedestrian => format!("arnis.jp_p{}", head.group),
            _ => format!("arnis.jp_{}", head.group),
        };
        let mut tags = vec!["arnis.jp_lamp".to_string(), group, lamp.tag().to_string()];
        tags.extend(extra.map(str::to_string));
        tags
    } else {
        Vec::new()
    };
    builder.part(
        (face.0, y, face.1),
        head.facing,
        0.0,
        out,
        (size.0 as f32, size.1 as f32, 0.02),
        if lit { lit_block } else { dark_block },
        tags,
        Some(if lit { LIT } else { DARK }),
    );
}

/// 始まりの色。upstream の時計と同じで、a の道が青、b の道が赤、a を渡る歩行者は赤。
fn shows_at_start(head: Head) -> Lamp {
    match (head.kind == Kind::Pedestrian, head.group) {
        (false, 'a') | (true, 'b') => Lamp::Green,
        _ => Lamp::Red,
    }
}

/// 横型の3灯。向いている側から見て、左から青・黄・赤。
fn car_head(builder: &mut Builder<'_, '_>, back: (f64, f64), y: f64, head: Head, scale: f64) {
    let k = if head.kind == Kind::Bike {
        scale * BIKE_SIZE
    } else {
        scale
    };
    let size = (CAR_BOX.0 * k, CAR_BOX.1 * k, CAR_BOX.2 * k);
    let face = housing(builder, back, y, head.facing, size, HOUSING);
    for (lamp, at) in [
        (Lamp::Green, -CAR_PITCH),
        (Lamp::Amber, 0.0),
        (Lamp::Red, CAR_PITCH),
    ] {
        let at = shifted(face, head.facing, at * k);
        let lens = CAR_LENS * k;
        // 四角を3枚重ねて、丸い灯に見せる。
        for (w, h, out) in [(1.0, 0.5, 0.010), (0.5, 1.0, 0.012), (0.8, 0.8, 0.014)] {
            plate(
                builder,
                at,
                y,
                head,
                (lens * w, lens * h),
                out,
                lamp,
                lamp.block(),
                UNLIT,
                None,
            );
        }
        // 灯の上のひさし。
        let hood = 0.18 * k;
        builder.part(
            (at.0, y + CAR_LENS * k / 2.0 + 0.02 * k, at.1),
            head.facing,
            0.0,
            hood / 2.0,
            ((CAR_LENS * k) as f32, (0.03 * k) as f32, hood as f32),
            HOUSING,
            Vec::new(),
            None,
        );
    }
}

/// 歩行者用の縦2灯。上が赤、下が青で、灯っている方に人の形が出る。
fn walk_head(builder: &mut Builder<'_, '_>, back: (f64, f64), y: f64, head: Head, scale: f64) {
    let k = scale;
    let size = (WALK_BOX.0 * k, WALK_BOX.1 * k, WALK_BOX.2 * k);
    let face = housing(builder, back, y, head.facing, size, HOUSING);
    for (lamp, up) in [
        (Lamp::Red, WALK_PITCH / 2.0),
        (Lamp::Green, -WALK_PITCH / 2.0),
    ] {
        let y = y + up * k;
        let lens = WALK_LENS * k;
        plate(
            builder,
            face,
            y,
            head,
            (lens, lens),
            0.010,
            lamp,
            lamp.block(),
            UNLIT,
            None,
        );
        for (w, h, dy) in [(0.05, 0.05, 0.085), (0.09, 0.15, -0.025)] {
            plate(
                builder,
                face,
                y + dy * k,
                head,
                (w * k, h * k),
                0.014,
                lamp,
                "minecraft:white_concrete",
                UNLIT,
                Some("arnis.jp_man"),
            );
        }
    }
}

/// 押しボタンの箱。歩道で待つ人の側（渡る向きの反対）に付ける。押したことは interaction が受け取り、
/// データパックの `traffic_jp/pressed` が信号を進める。
fn button(
    builder: &mut Builder<'_, '_>,
    centre: (f64, f64),
    ground: f64,
    walkers: &[Head],
    scale: f64,
) {
    let k = scale;
    let head = walkers[0];
    let facing = (-head.facing.0, -head.facing.1);
    let y = ground + BUTTON_HEIGHT * k;
    let size = (BUTTON_BOX.0 * k, BUTTON_BOX.1 * k, BUTTON_BOX.2 * k);
    let back = forward(centre, facing, POST_HALF);
    let face = housing(builder, back, y, facing, size, "minecraft:yellow_concrete");
    for (w, h, dy, out, block) in [
        (0.17, 0.09, 0.09, 0.01, HOUSING),
        (0.10, 0.10, -0.07, 0.02, "minecraft:red_concrete"),
    ] {
        builder.part(
            (face.0, y + dy * k, face.1),
            facing,
            0.0,
            out,
            ((w * k) as f32, (h * k) as f32, 0.04),
            block,
            Vec::new(),
            None,
        );
    }
    let mut tags = vec![Value::String("arnis.jp_button".to_string())];
    for group in ['a', 'b'] {
        if walkers.iter().any(|h| h.group == group) {
            tags.push(Value::String(format!("arnis.jp_push_{group}")));
        }
    }
    let side = (BUTTON_BOX.1 * k + 0.2) as f32;
    let middle = forward(back, facing, size.2);
    let extra = HashMap::from([
        ("width".to_string(), Value::Float(side)),
        ("height".to_string(), Value::Float(side)),
        // 押すと腕を振る。
        ("response".to_string(), Value::Byte(1)),
        ("Tags".to_string(), Value::List(tags)),
    ]);
    let seed = builder.next_seed();
    builder.editor.add_entity_exact(
        "minecraft:interaction",
        middle.0,
        y - f64::from(side) / 2.0,
        middle.1,
        seed,
        extra,
    );
}

#[cfg(test)]
mod tests;
