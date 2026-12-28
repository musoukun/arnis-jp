//! arnis-jp: エレベーターの入り口。歩道に立つ、黒い枠・青い看板・ガラスの横壁の囲い。
//!
//! 幅6・奥行き2・高さ4で、奥の壁とその扉はエレベーターの側（`bridge_lift`）が持つ。
//! 看板は会社ごとに違うので、文字は「エレベーター Elevator」だけにする。

use super::letters::{self, Line};
use crate::block_definitions::*;
use crate::element_processing::stations::{put_with, Xz};
use crate::world_editor::WorldEditor;

/// 左右の側面の壁の列。間の4マスが、かごの幅になる。列 -1 と 0 の間が真ん中。
pub(crate) const LEFT: i32 = -3;
pub(crate) const RIGHT: i32 = 2;
/// 正面から、扉の付く奥の壁までの奥行き。奥の壁は含まない。
pub(crate) const DEPTH: i32 = 2;
/// 床から看板の帯まで。
pub(crate) const BAND: i32 = 4;

/// 入り口1つ。(j, l) は、正面から奥へ j、奥を向いて右へ l。
pub(crate) struct LiftEntrance {
    /// 正面の、列0のマス。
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
        for l in LEFT..=RIGHT {
            let side = l == LEFT || l == RIGHT;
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
                _ if l == -1 || l == 0 => SEA_LANTERN,
                _ => SMOOTH_STONE,
            };
            set(j, l, BAND, plain(top));
        }
    }
    let out = (-e.0, -e.1);
    let (x, z) = at(0, 0);
    if editor.owns(x, z) && editor.in_bounds(x, z) {
        // 帯の面から少し浮かせる。真ん中は、列 -1 との境目。
        let face =
            |c: i32, o: i32, q: i32| f64::from(c) + 0.5 + 0.52 * f64::from(o) - 0.5 * f64::from(q);
        let line = Line {
            text: "エレベーター Elevator",
            color: "white",
            width: f64::from(RIGHT - LEFT - 1) - 0.4,
            high: 1.0,
        };
        let spot = (
            face(x, out.0, q.0),
            f64::from(street + BAND),
            face(z, out.1, q.1),
        );
        letters::write(
            editor,
            spot,
            out,
            &line,
            i64::from(x) << 32 | i64::from(z as u32),
        );
    }
}
