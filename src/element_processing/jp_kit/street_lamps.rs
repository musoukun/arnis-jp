//! arnis-jp: 日本の道の街灯。塀の柱から道路の上へ腕を伸ばし、先を横向きのエンドロッドで光らせる。
//!
//! 形は作例の動画「交差点の作り方」（<https://www.youtube.com/watch?v=Bg2DWQPdNKQ>）を手本にした。
//! 置く場所は upstream と同じ（地図の `highway=street_lamp` と、`lit=yes` の道）。

use crate::block_definitions::*;
use crate::element_processing::structure_kit::{facing_name, with_props};
use crate::floodfill_cache::RoadMaskBitmap;
use crate::world_editor::WorldEditor;

/// 柱の段数（地面のすぐ上から、腕の付く段まで）。
const POST: i32 = 6;
/// 腕の長さ。
const ARM: i32 = 2;
/// 道路をさがす距離。
const REACH: i32 = 8;
/// 別の街灯があれば置かない距離。
const NEIGHBOUR: i32 = 3;
pub(super) const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const PARTS: &[Block] = &[ANDESITE_WALL, SMOOTH_STONE_SLAB, END_ROD, IRON_TRAPDOOR];

/// `d` の向きに、道路がどれだけ近くて広いか。無ければ 0。
pub(super) fn road_score(x: i32, z: i32, d: (i32, i32), road: &RoadMaskBitmap) -> i32 {
    (1..=REACH)
        .filter(|&k| road.contains(x + d.0 * k, z + d.1 * k))
        .map(|k| REACH + 1 - k)
        .sum()
}

/// 腕を伸ばす向き。道路が近くて広い側。まわりに道路が無ければ北。
fn toward_road(x: i32, z: i32, road: &RoadMaskBitmap) -> (i32, i32) {
    let score = |d: (i32, i32)| road_score(x, z, d, road);
    let best = DIRS.iter().map(|&d| score(d)).max().unwrap_or(0);
    *DIRS.iter().find(|&&d| score(d) == best).unwrap_or(&DIRS[0])
}

/// 街灯を1本。`base` は柱が立つ面の高さ。
pub(crate) fn place(editor: &mut WorldEditor, x: i32, z: i32, base: i32, road: &RoadMaskBitmap) {
    let r = NEIGHBOUR + ARM;
    let crowded = (-r..=r).any(|dx| {
        (-r..=r).any(|dz| {
            (base + 2..=base + 9)
                .any(|y| editor.check_for_block_absolute(x + dx, y, z + dz, Some(&[END_ROD]), None))
        })
    });
    if crowded {
        return;
    }
    let d = toward_road(x, z, road);
    let facing = facing_name(d);
    editor.register_lamp(x, z);
    for dy in 1..=POST {
        // 腕の段だけ、塀を腕の側へつなぐ。
        let mut props = vec![("up", "true")];
        if dy == POST {
            props.push((facing, "low"));
        }
        let wall = with_props(ANDESITE_WALL, &props);
        editor.set_block_with_properties_absolute(wall, x, base + dy, z, None, None);
    }
    for i in 1..=ARM {
        let (ax, az) = (x + d.0 * i, z + d.1 * i);
        let bar = if i == ARM {
            with_props(END_ROD, &[("facing", facing)])
        } else {
            with_props(SMOOTH_STONE_SLAB, &[("type", "top")])
        };
        let cap = with_props(
            IRON_TRAPDOOR,
            &[("facing", facing), ("half", "bottom"), ("open", "false")],
        );
        editor.set_block_with_properties_absolute(bar, ax, base + POST, az, None, None);
        editor.set_block_with_properties_absolute(cap, ax, base + POST + 1, az, None, None);
    }
}

/// 水が足元まで来た街灯を片付ける。街灯は水より先に建つので、水を入れたあとでしか分からない。
/// 考え方は upstream の `drop_lamps_in_water` と同じ。
pub(crate) fn drop_in_water(editor: &mut WorldEditor) {
    for (x, z) in editor.take_lamps() {
        let is = |ed: &WorldEditor, y: i32, block: Block| {
            ed.check_for_block_absolute(x, y, z, Some(&[block]), None)
        };
        let ground = editor.get_ground_level(x, z);
        // 橋の上の街灯は、地面からずっと上にある。
        let Some(top) = (ground + 1..=ground + 12)
            .rev()
            .find(|&y| is(editor, y, ANDESITE_WALL))
        else {
            continue;
        };
        let mut foot = top;
        while foot > top - POST + 1 && is(editor, foot - 1, ANDESITE_WALL) {
            foot -= 1;
        }
        if !is(editor, foot - 1, WATER) {
            continue;
        }
        for y in foot..=top {
            editor.set_block_absolute(AIR, x, y, z, Some(PARTS), None);
        }
        for d in DIRS {
            for i in 1..=ARM {
                for y in [top, top + 1] {
                    let (ax, az) = (x + d.0 * i, z + d.1 * i);
                    editor.set_block_absolute(AIR, ax, y, az, Some(PARTS), None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::coordinate_system::geographic::LLBBox;
    use std::path::PathBuf;

    fn street(check: impl FnOnce(&mut WorldEditor, &RoadMaskBitmap)) {
        let xzbbox = XZBBox::rect_from_min_max(0, 0, 60, 60).unwrap();
        let llbbox = LLBBox::new(34.55, 135.50, 34.56, 135.51).unwrap();
        let mut editor = WorldEditor::new(PathBuf::from("/dev/null/unused"), &xzbbox, llbbox);
        let mut road = RoadMaskBitmap::new(&xzbbox);
        for x in 25..=35 {
            for z in 0..=60 {
                road.set(x, z);
            }
        }
        check(&mut editor, &road);
    }

    fn rods(editor: &WorldEditor) -> Vec<(i32, i32)> {
        let lit = |x, z| editor.check_for_block_absolute(x, POST, z, Some(&[END_ROD]), None);
        (0..=60)
            .flat_map(|x| (0..=60).map(move |z| (x, z)))
            .filter(|&(x, z)| lit(x, z))
            .collect()
    }

    #[test]
    fn the_arm_reaches_towards_the_road() {
        street(|editor, road| {
            place(editor, 22, 30, 0, road);
            place(editor, 38, 45, 0, road);
            place(editor, 23, 31, 0, road);
            assert_eq!(
                rods(editor),
                vec![(24, 30), (36, 45)],
                "となりの3本目は建てない"
            );
        });
    }

    #[test]
    fn a_lamp_the_water_reached_goes_whole() {
        street(|editor, road| {
            place(editor, 22, 30, 0, road);
            place(editor, 38, 45, 0, road);
            editor.set_block_absolute(WATER, 22, 0, 30, None, Some(&[]));
            drop_in_water(editor);
            assert_eq!(rods(editor), vec![(36, 45)]);
            for y in 1..=POST + 1 {
                for (x, z) in [(22, 30), (23, 30), (24, 30)] {
                    assert!(!editor.check_for_block_absolute(x, y, z, Some(PARTS), None));
                }
            }
        });
    }
}
