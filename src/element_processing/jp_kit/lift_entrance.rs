//! arnis-jp: エレベーターの入り口。歩道に立つ、黒い枠・青い看板・ガラスの横壁の囲いと、銀色の両開きの扉。
//!
//! 幅7・奥行き2・高さ4の囲いで、奥の壁に2マス幅の扉が2組付く。左の扉は前の感圧板で開き、
//! 右の扉は出口なので開いたまま。扉のマスには水が流れ込まないので、水流エレベーターの口の水も止まる。
//! 看板は会社ごとに違うので、文字は「エレベーター Elevator」だけにする。

use super::letters::{self, Line};
use crate::block_definitions::*;
use crate::element_processing::stations::{facing_of, put_with, Xz};
use crate::element_processing::structure_kit::{facing_name, with_props};
use crate::world_editor::WorldEditor;

/// 真ん中から側面の壁まで。
pub(crate) const HALF: i32 = 3;
/// 正面から、扉の付く奥の壁までの奥行き。奥の壁は含まない。
pub(crate) const DEPTH: i32 = 2;
/// 床から看板の帯まで。
pub(crate) const BAND: i32 = 4;
/// 扉の高さ。
const DOOR: i32 = 2;

/// 入り口1つ。(j, l) は、正面から奥へ j、奥を向いて右へ l。
pub(crate) struct LiftEntrance {
    /// 正面の列の真ん中。
    pub(crate) front: Xz,
    /// 正面から奥へ。
    pub(crate) e: Xz,
    /// 床の高さ。
    pub(crate) street: i32,
}

pub(crate) fn render(editor: &mut WorldEditor, entrance: &LiftEntrance) {
    let LiftEntrance { front, e, street } = *entrance;
    let q = (-e.1, e.0);
    let at = |j: i32, l: i32| (front.0 + e.0 * j + q.0 * l, front.1 + e.1 * j + q.1 * l);
    let mut set = |j: i32, l: i32, up: i32, block: BlockWithProperties| {
        let (x, z) = at(j, l);
        if editor.in_bounds(x, z) {
            put_with(editor, block, x, street + up, z);
        }
    };
    let plain = BlockWithProperties::simple;

    for j in 0..DEPTH {
        for l in -HALF..=HALF {
            let side = l.abs() == HALF;
            // 床は灰色のタイル。真ん中に点字ブロックを通す。
            let floor = if l == 0 {
                YELLOW_TERRACOTTA
            } else {
                POLISHED_ANDESITE
            };
            set(j, l, 0, plain(floor));
            for up in 1..BAND {
                let block = match (side, j, up) {
                    (true, 0, _) => BLACK_CONCRETE,
                    (true, _, 1) => WHITE_CONCRETE,
                    (true, _, _) => GLASS,
                    _ => AIR,
                };
                set(j, l, up, plain(block));
            }
            // 正面の帯は青い看板、奥は明かりの付いた天井。
            let top = match (side, j) {
                (true, _) => BLACK_CONCRETE,
                (_, 0) => BLUE_CONCRETE,
                _ if l.abs() <= 1 => SEA_LANTERN,
                _ => SMOOTH_STONE,
            };
            set(j, l, BAND, plain(top));
        }
    }
    // 奥の壁。扉のまわりはステンレス、その上は白い板。
    for l in -HALF..=HALF {
        for up in 1..=BAND {
            let block = if up > DOOR {
                WHITE_CONCRETE
            } else {
                IRON_BLOCK
            };
            set(DEPTH, l, up, plain(block));
        }
    }
    let facing = facing_name(e);
    for (l, hinge, open) in [
        (-2, "left", "false"),
        (-1, "right", "false"),
        (1, "left", "true"),
        (2, "right", "true"),
    ] {
        for (up, half) in [(1, "lower"), (DOOR, "upper")] {
            let door = with_props(
                IRON_DOOR,
                &[
                    ("facing", facing),
                    ("half", half),
                    ("hinge", hinge),
                    ("open", open),
                    ("powered", "false"),
                ],
            );
            set(DEPTH, l, up, door);
        }
    }
    for l in [-2, -1] {
        set(DEPTH - 1, l, 1, plain(STONE_PRESSURE_PLATE));
    }

    let out = (-e.0, -e.1);
    for (l, words) in [(-2, "↑ のぼり"), (2, "↓ くだり")] {
        let (x, z) = at(DEPTH, l);
        editor.place_wall_sign(x, street + DOOR + 1, z, facing_of(out), &["", words]);
    }
    let (x, z) = at(0, 0);
    if editor.owns(x, z) && editor.in_bounds(x, z) {
        // 帯の面から少し浮かせる。
        let face = |c: i32, o: i32| f64::from(c) + 0.5 + 0.52 * f64::from(o);
        let line = Line {
            text: "エレベーター Elevator",
            color: "white",
            width: f64::from(2 * HALF - 1) - 0.4,
            high: 1.0,
        };
        let spot = (face(x, out.0), f64::from(street + BAND), face(z, out.1));
        letters::write(
            editor,
            spot,
            out,
            &line,
            i64::from(x) << 32 | i64::from(z as u32),
        );
    }
}
