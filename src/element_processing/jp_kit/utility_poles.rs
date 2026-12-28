//! arnis-jp: 日本の電柱と、柱の間に張る3本の電線。
//!
//! 柱と変圧器の形は動画「電柱の作り方」（<https://www.youtube.com/watch?v=ij8YSozE8XE>）を、
//! 電線の受け方は動画「リアルな電線の作り方」（<https://www.youtube.com/shorts/N4ixnUDoWVg>）を手本にした。
//! 1つ目の動画にある鉄格子は置かない。
//!
//! 鎖を宙に浮かせないために、次の3つを守る。
//! - 鎖は柱の手前で止め、腕（鉄のトラップドア）の裏に付けたレバーの先で受ける。
//! - 電線は、両端に電柱か鉄塔がある区間にだけ張る（[`held`]）。
//! - 斜めの区間と、高さの違う区間は、傾けた鎖でつなぐ（[`Span::string`]。Java 版だけ）。
//!
//! 柱を置く場所は upstream と同じ（地図の `power=pole`）。

use super::street_lamps::{road_score, DIRS};
use crate::block_definitions::*;
use crate::element_processing::structure_kit::{
    display_between, facing_name, mix, with_prop, with_props,
};
use crate::floodfill_cache::RoadMaskBitmap;
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
use crate::world_editor::{WorldEditor, WorldFormat};
use fastnbt::Value;
use fnv::FnvHashMap;
use std::collections::HashMap;

type Xz = (i32, i32);

/// 柱の段数。地図に高さがあれば、この範囲に収めて使う。
const HEIGHT: i32 = 14;
const HEIGHT_RANGE: (i32, i32) = (10, 16);
/// 電線は、柱のてっぺんから数えてこの段だけ下。腕はその1段上。
const WIRE_DROP: i32 = 2;
/// 外側の電線の、真ん中の電線からの距離。
pub(in crate::element_processing) const SPREAD: i32 = 1;
/// 柱から鎖の端までの距離。間の1マスにレバーが付く。
const REACH: i32 = 2;
/// 傾けた鎖の1本の長さ。鎖のブロックを引き伸ばして、置く数を減らす。
const PIECE: f64 = 3.0;

fn power(tags: &HashMap<String, String>) -> Option<&str> {
    tags.get("power").map(String::as_str)
}

pub(super) fn is_pole(node: &ProcessedNode) -> bool {
    power(&node.tags) == Some("pole")
}

fn height(tags: &HashMap<String, String>) -> i32 {
    tags.get("height")
        .and_then(|h| h.trim_end_matches('m').trim().parse::<f64>().ok())
        .map_or(HEIGHT, |h| h.round() as i32)
        .clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1)
}

/// 電線が付く高さ（柱の立つ面から数えて）。
pub(in crate::element_processing) fn wire_height(tags: &HashMap<String, String>) -> i32 {
    height(tags) - WIRE_DROP
}

/// 電線を渡す点。電柱の付く線と配電線は、電柱か鉄塔の点だけを残す。
/// 支える物の無い点まで張ると、鎖の端が宙に浮く。
pub(in crate::element_processing) fn held(way: &ProcessedWay) -> Vec<&ProcessedNode> {
    let on_poles = power(&way.tags) == Some("minor_line") || way.nodes.iter().any(is_pole);
    way.nodes
        .iter()
        .filter(|n| !on_poles || matches!(power(&n.tags), Some("pole" | "tower")))
        .collect()
}

/// 2点の間に張る3本の電線。電柱の側は、レバーの分だけ手前で止まる。
pub(in crate::element_processing) struct Span {
    /// 電線が進む向きと、最初の列の真ん中。
    d: Xz,
    from: Xz,
    /// 最後の列の番号（最初は 0）。負なら、近すぎて張れない。
    last: i32,
    /// 終わりまでに横へずれる長さ。
    aside: i32,
    /// 外側の電線の、始まりと終わりでの広がり。
    spreads: (i32, i32),
}

/// どちらも電柱でなければ None（upstream の張り方のまま）。
pub(in crate::element_processing) fn span(
    start: &ProcessedNode,
    end: &ProcessedNode,
    spreads: (i32, i32),
) -> Option<Span> {
    if !is_pole(start) && !is_pole(end) {
        return None;
    }
    let d = heading(start, end);
    let inset = |n: &ProcessedNode| if is_pole(n) { REACH } else { 0 };
    let (a, b) = (inset(start), inset(end));
    let from = (start.x + d.0 * a, start.z + d.1 * a);
    let (dx, dz) = (end.x - d.0 * b - from.0, end.z - d.1 * b - from.1);
    Some(Span {
        d,
        from,
        last: dx * d.0 + dz * d.1,
        aside: if d.0 != 0 { dz } else { dx },
        spreads,
    })
}

impl Span {
    pub(in crate::element_processing) fn is_empty(&self) -> bool {
        self.last < 0
    }

    /// `k` 本目（-1, 0, 1）の電線の、`i` 列目での横の位置。
    fn lane(&self, k: i32, i: i32) -> f64 {
        let t = f64::from(i) / f64::from(self.last.max(1));
        let (s0, s1) = (f64::from(self.spreads.0), f64::from(self.spreads.1));
        f64::from(self.aside) * t + f64::from(k) * (s0 + (s1 - s0) * t)
    }

    /// `i` 列目で `k` 本目が通るマス。
    fn cell(&self, k: i32, i: i32) -> Xz {
        let lane = self.lane(k, i).round() as i32;
        if self.d.0 != 0 {
            (self.from.0 + self.d.0 * i, self.from.1 + lane)
        } else {
            (self.from.0 + lane, self.from.1 + self.d.1 * i)
        }
    }

    /// 列ごとの、電線が通るマス。
    pub(in crate::element_processing) fn columns(&self) -> Vec<Vec<Xz>> {
        let column = |i: i32| (-1..=1).map(|k| self.cell(k, i)).collect();
        (0..=self.last).map(column).collect()
    }

    /// 列ごとの高さ `heights` で、鎖を張る。
    ///
    /// 鎖のブロックは、横や上下へ1マスずれるたびに切れて見える。
    /// Java 版でまっすぐ水平に張れない区間は、傾けた鎖（block_display）を端から端までつなぐ。
    pub(in crate::element_processing) fn string(&self, editor: &mut WorldEditor, heights: &[i32]) {
        let straight = self.aside == 0
            && self.spreads.0 == self.spreads.1
            && heights.iter().all(|&y| y == heights[0]);
        if !straight && editor.format() == WorldFormat::JavaAnvil {
            let bends = bends(heights);
            for k in -1..=1 {
                for pair in bends.windows(2) {
                    self.slant(editor, k, pair[0], pair[1], heights);
                }
            }
            return;
        }
        let chain = if self.d.0 != 0 { CHAIN_X } else { CHAIN_Z };
        for (i, &y) in (0..).zip(heights) {
            for k in -1..=1 {
                let (x, z) = self.cell(k, i);
                editor.set_block_absolute(chain, x, y, z, None, None);
            }
        }
    }

    /// `k` 本目の、`a` 列目から `b` 列目までを、傾けた鎖でつなぐ。
    fn slant(&self, editor: &mut WorldEditor, k: i32, a: i32, b: i32, heights: &[i32]) {
        let point = |i: i32| {
            // 両端は、レバーに触れるマスの面まで伸ばす。
            let out = if i == 0 {
                -0.5
            } else if i == self.last {
                0.5
            } else {
                0.0
            };
            let (along, lane) = (f64::from(i) + out, self.lane(k, i));
            let (dx, dz) = (f64::from(self.d.0), f64::from(self.d.1));
            [
                f64::from(self.from.0) + 0.5 + dx * along + dz.abs() * lane,
                f64::from(heights[i as usize]) + 0.5,
                f64::from(self.from.1) + 0.5 + dz * along + dx.abs() * lane,
            ]
        };
        let (p, q) = (point(a), point(b));
        let length = (0..3).map(|n| (q[n] - p[n]).powi(2)).sum::<f64>().sqrt();
        let pieces = (length / PIECE).round().max(1.0) as i32;
        let at = |n: i32| {
            let t = f64::from(n) / f64::from(pieces);
            [0, 1, 2].map(|m| p[m] + (q[m] - p[m]) * t)
        };
        for n in 0..pieces {
            let (from, to) = (at(n), at(n + 1));
            let state = HashMap::from([
                (
                    "Name".to_string(),
                    Value::String("minecraft:chain".to_string()),
                ),
                (
                    "Properties".to_string(),
                    Value::Compound(HashMap::from([(
                        "axis".to_string(),
                        Value::String("z".to_string()),
                    )])),
                ),
            ]);
            // 同じ鎖は、どの区画が置いても同じ番号になる。
            let seed = from
                .iter()
                .chain(&to)
                .fold(0, |h, v| mix(h, (v * 1000.0).round() as i64 as u64));
            display_between(editor, from, to, 1.0, 0.0, state, seed as i64);
        }
    }
}

/// 電線が折れる列。始まりと終わりと、橋や地面をよけて真っすぐな線から外れる所。
fn bends(heights: &[i32]) -> Vec<i32> {
    fn split(heights: &[i32], a: usize, b: usize, out: &mut Vec<i32>) {
        let (ya, yb) = (f64::from(heights[a]), f64::from(heights[b]));
        let off = |i: usize| {
            let t = (i - a) as f64 / (b - a) as f64;
            (f64::from(heights[i]) - (ya + (yb - ya) * t)).abs()
        };
        let far = (a + 1..b).max_by(|&i, &j| off(i).total_cmp(&off(j)));
        // 1マスまでは、高さを整数にした時の丸め。
        if let Some(i) = far.filter(|&i| off(i) > 1.0) {
            split(heights, a, i, out);
            split(heights, i, b, out);
        } else {
            out.push(b as i32);
        }
    }
    let mut out = vec![0];
    if heights.len() > 1 {
        split(heights, 0, heights.len() - 1, &mut out);
    }
    out
}

/// `start` から `end` へ向かう、東西南北のうち一番近い向き。
fn heading(start: &ProcessedNode, end: &ProcessedNode) -> Xz {
    let (dx, dz) = (end.x - start.x, end.z - start.z);
    if dx.abs() >= dz.abs() {
        (if dx < 0 { -1 } else { 1 }, 0)
    } else {
        (0, if dz < 0 { -1 } else { 1 })
    }
}

/// 電柱ごとの、電線が出ていく向き（[`DIRS`] の順）。
#[derive(Default)]
pub(crate) struct Poles(FnvHashMap<Xz, [bool; 4]>);

impl Poles {
    pub(super) fn plan(elements: &[ProcessedElement]) -> Self {
        let mut poles = Self::default();
        for element in elements {
            let ProcessedElement::Way(way) = element else {
                continue;
            };
            if !matches!(power(&way.tags), Some("line" | "minor_line")) {
                continue;
            }
            for pair in held(way).windows(2) {
                if span(pair[0], pair[1], (SPREAD, SPREAD)).is_some_and(|s| !s.is_empty()) {
                    poles.join(pair[0], pair[1]);
                    poles.join(pair[1], pair[0]);
                }
            }
        }
        poles
    }

    fn join(&mut self, from: &ProcessedNode, to: &ProcessedNode) {
        if !is_pole(from) {
            return;
        }
        let d = heading(from, to);
        let used = self.0.entry((from.x, from.z)).or_default();
        for (flag, dir) in used.iter_mut().zip(DIRS) {
            *flag |= dir == d;
        }
    }

    /// 電柱を1本。
    pub(in crate::element_processing) fn place(
        &self,
        editor: &mut WorldEditor,
        node: &ProcessedNode,
        road: &RoadMaskBitmap,
    ) {
        let (x, z) = (node.x, node.z);
        let wires = self.0.get(&(x, z)).copied().unwrap_or_default();
        let score = DIRS.map(|d| road_score(x, z, d, road));
        let rows = arm_rows(wires, score);
        // 変圧器は、腕の無い向きのうち、道路に近い側に付ける。
        let side = (0..4)
            .filter(|&i| !rows[i])
            .max_by_key(|&i| (score[i], std::cmp::Reverse(i)));
        let pole = Pole {
            x,
            z,
            base: editor.get_ground_level(x, z),
            height: height(&node.tags),
        };
        pole.shaft(editor, rows, side);
        for i in (0..4).filter(|&i| rows[i]) {
            pole.arm(editor, DIRS[i], wires[i]);
        }
        if let Some(i) = side {
            pole.transformer(editor, DIRS[i], !rows[(i + 2) % 4]);
        }
    }
}

/// 腕を付ける向き。まっすぐ通る電柱と端の電柱は柱の前後に、曲がり角と分かれ道は電線の出る向きに付ける。
/// 電線の無い電柱は、道路に沿って電線が通る向きにする。
fn arm_rows(wires: [bool; 4], score: [i32; 4]) -> [bool; 4] {
    let (z_axis, x_axis) = (wires[0] || wires[2], wires[1] || wires[3]);
    match (z_axis, x_axis) {
        (true, true) => wires,
        (true, false) => [true, false, true, false],
        (false, true) => [false, true, false, true],
        (false, false) => {
            let road_on_x = score[1].max(score[3]) > score[0].max(score[2]);
            [road_on_x, !road_on_x, road_on_x, !road_on_x]
        }
    }
}

struct Pole {
    x: i32,
    z: i32,
    /// 柱が立つ面の高さ。
    base: i32,
    height: i32,
}

impl Pole {
    /// 柱から `d` の向きへ `out`、横へ `aside` のマスに、てっぺんから `drop` 段下で置く。
    fn put(
        &self,
        editor: &mut WorldEditor,
        block: BlockWithProperties,
        d: Xz,
        (out, aside): (i32, i32),
        drop: i32,
    ) {
        editor.set_block_with_properties_absolute(
            block,
            self.x + d.0 * out - d.1 * aside,
            self.base + self.height - drop,
            self.z + d.1 * out + d.0 * aside,
            None,
            None,
        );
    }

    /// 塀の柱。腕の段では腕のある向きへ、変圧器の段では変圧器へつなぐ。
    fn shaft(&self, editor: &mut WorldEditor, rows: [bool; 4], side: Option<usize>) {
        for drop in 0..self.height {
            let joined = |i: usize| match drop {
                1 => rows[i] || side.is_some_and(|s| s == i || (s + 2) % 4 == i),
                6 => side == Some(i),
                _ => false,
            };
            let mut props = vec![("up", "true")];
            props.extend(
                (0..4)
                    .filter(|&i| joined(i))
                    .map(|i| (facing_name(DIRS[i]), "low")),
            );
            let wall = with_props(ANDESITE_WALL, &props);
            self.put(editor, wall, (0, 0), (0, 0), drop);
        }
    }

    /// 鉄のトラップドア3枚の腕。電線が来る側は、裏のレバーを電線のほうへ倒して鎖の端を受ける。
    fn arm(&self, editor: &mut WorldEditor, d: Xz, wired: bool) {
        for aside in -SPREAD..=SPREAD {
            let plate = with_props(
                IRON_TRAPDOOR,
                &[
                    ("facing", facing_name(d)),
                    ("half", "bottom"),
                    ("open", "false"),
                ],
            );
            self.put(editor, plate, d, (1, aside), WIRE_DROP - 1);
            if wired {
                // 天井に付けた、入っていないレバーは、facing の逆へ倒れる。
                // 入れると、上のトラップドアが開いてしまう。
                let lever = with_props(
                    LEVER,
                    &[
                        ("face", "ceiling"),
                        ("facing", facing_name((-d.0, -d.1))),
                        ("powered", "false"),
                    ],
                );
                self.put(editor, lever, d, (1, aside), WIRE_DROP);
            }
        }
    }

    /// 変圧器と、腕の先から変圧器の前へ下ろす引き下げ線。`both` なら反対側にも短い腕を出す。
    fn transformer(&self, editor: &mut WorldEditor, d: Xz, both: bool) {
        let to_pole = facing_name((-d.0, -d.1));
        let slab = |block| with_prop(block, "type", "bottom");
        for out in [1, 2] {
            self.put(editor, slab(POLISHED_ANDESITE_SLAB), d, (out, 0), 1);
        }
        if both {
            self.put(editor, slab(POLISHED_ANDESITE_SLAB), d, (-1, 0), 1);
        }
        self.put(editor, slab(ANDESITE_SLAB), d, (1, 0), 5);
        let body = with_prop(POLISHED_BASALT, "axis", "y");
        self.put(editor, body, d, (1, 0), 6);
        let foot = with_props(HOPPER, &[("facing", to_pole), ("enabled", "true")]);
        self.put(editor, foot, d, (1, 0), 7);
        for drop in 2..=6 {
            let chain = BlockWithProperties::simple(CHAIN_Y);
            self.put(editor, chain, d, (2, 0), drop);
        }
        let gate = with_props(OAK_FENCE_GATE, &[("facing", to_pole), ("open", "true")]);
        self.put(editor, gate, d, (2, 0), 7);
    }
}

#[cfg(test)]
mod tests;
