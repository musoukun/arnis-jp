//! arnis-jp: 日本の送電鉄塔（`power=tower`）と、そこに架かる送電線。
//!
//! 形は作例の動画「Minecraft Transmission Tower Power Line Tutorial」
//! （<https://www.youtube.com/watch?v=qT8IHJbHroE>）を手本にした。高さは36マス。安山岩の塀の柱を、
//! 上へ行くほど内側へ寄せて5段（4・6・7・6・11マス）に積み、間を鉄のトラップドア・鉄格子・鎖で組む。
//! いちばん上の段に、ハーフブロックの腕を左右3本ずつ出し、先の碍子（ネザーレンガのフェンス）から
//! 電線を下げる。
//!
//! 置く場所は upstream と同じ（地図の `power=tower`）。腕は、架かる送電線と直角の向きに出す。
//! 電柱につながる区間の電線は、電柱と同じ3本を [`super::utility_poles`] が張る。
//! 電線が建物に当たる所では、近い鉄塔の足元に [`EXTENSIONS`] を継ぎ足して、電線を屋根の上に通す。

use super::utility_poles;
use crate::block_definitions::*;
use crate::bresenham::bresenham_line;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::element_processing::buildings;
use crate::element_processing::power;
use crate::element_processing::structure_kit::{facing_name, with_props};
use crate::jp_export::JpGeneration;
use crate::osm_parser::{ProcessedElement, ProcessedMemberRole, ProcessedNode, ProcessedWay};
use crate::world_editor::WorldEditor;
use fnv::{FnvHashMap, FnvHashSet};
use std::collections::HashMap;

/// 塔の1段。四隅に柱が立ち、4つの面は同じ模様になる。
struct Tier<'a> {
    /// 中心から柱までの距離。
    half: i32,
    /// 柱のいちばん下の行（塔の足元の行が 0）と、柱の高さ。
    base: i32,
    legs: i32,
    /// 模様のいちばん下の行。
    first: i32,
    /// 面の模様。下の行から順に、1行を「柱のとなり → 面の真ん中」で書き、反対側は左右対称。
    /// `|` 鉄格子、`:` 縦の鎖、`-` 横の鎖、`_` `^` 下付き・上付きのトラップドア、
    /// `b` `t` 下付き・上付きのハーフブロック、`.` 空き。
    rows: &'a [&'a str],
}

impl Tier<'_> {
    fn has_leg(&self, row: i32) -> bool {
        (self.base..self.base + self.legs).contains(&row)
    }
}

const TIERS: [Tier<'static>; 5] = [
    Tier {
        half: 5,
        base: 0,
        legs: 4,
        first: 0,
        rows: &["^^t..", "tb.bt", "|____"],
    },
    // 上の行は、柱の上に渡す梁。
    Tier {
        half: 4,
        base: 4,
        legs: 6,
        first: 3,
        rows: &[
            "|...", ".|..", "^^|.", ".|.|", "|.|:", ".|.:", "|..:", "___b",
        ],
    },
    Tier {
        half: 3,
        base: 10,
        legs: 7,
        first: 10,
        rows: &["|..", ".|.", "--|", ".|.", "|.^", "__:", ".|:"],
    },
    Tier {
        half: 2,
        base: 17,
        legs: 6,
        first: 17,
        rows: &["|.", "__", ".|", "|.", "__", ".|"],
    },
    Tier {
        half: 1,
        base: 23,
        legs: 11,
        first: 23,
        rows: &["|", "^", "|", "-", "|", "^", "|", "-", "|", "^"],
    },
];

/// 4段目の内側、面の真ん中に立てる鉄格子の行。
const INNER_BARS: [i32; 2] = [19, 22];
/// 腕の先の（中心からの距離, 行）。下の腕から順。
const ARMS: [(i32, i32); 3] = [(4, 25), (5, 29), (4, 33)];
/// 塔のてっぺんの行。
const PEAK: i32 = 35;

/// 足元に継ぎ足す段の、中心から柱までの距離。上から順に、下へ行くほど広がる。
/// 1段の高さは距離の2倍で、面いっぱいに筋交いを X に組む。いちばん下の段は、下半分を省いた
/// 山形の筋交いにもできる。
const EXTENSIONS: [i32; 4] = [6, 7, 8, 9];
/// 継ぎ足せる段の数。半分の高さの段を1と数える。
const MAX_SECTIONS: usize = 2 * EXTENSIONS.len();
/// 電線を、建物の見込みの高さ（たいてい壁の上）よりこれだけ上に通す。屋根と、屋上に載る物の分。
/// 北花田の建物770棟では、98% が壁の上から8マスまでに収まる。
const ROOF_CLEARANCE: i32 = 8;
/// 電線からこのマス数までの建物を、電線の下にあるとみなす。軒やベランダの分。
const EAVES: i32 = 2;
/// 電線の近くの建物をさがすときの、マス目の大きさ。
const GRID: i32 = 32;

/// 足元に継ぎ足す `sections` 段の、(中心から柱までの距離, 高さ)。上から順。
fn extensions(sections: usize) -> impl Iterator<Item = (i32, i32)> {
    let height = move |(n, &half): (usize, &i32)| (half, half * (sections - 2 * n).min(2) as i32);
    let used = sections.div_ceil(2);
    EXTENSIONS[..used].iter().enumerate().map(height)
}

/// 足元に `sections` 段を継ぎ足したときに、塔が高くなるマス数。
fn lift_of(sections: usize) -> i32 {
    extensions(sections).map(|(_, height)| height).sum()
}

/// 腕を出す向き。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arms {
    AlongX,
    AlongZ,
}

impl Arms {
    /// `(dx, dz)` へ進む送電線と直角になる向き。
    fn across(dx: f64, dz: f64) -> Self {
        if dx.abs() >= dz.abs() {
            Self::AlongZ
        } else {
            Self::AlongX
        }
    }

    /// 腕の向きに `a`、線の向きに `l` 進んだときの (x, z) のずれ。
    fn offset(self, a: i32, l: i32) -> (i32, i32) {
        match self {
            Self::AlongX => (a, l),
            Self::AlongZ => (l, a),
        }
    }
}

/// 地図の鉄塔の、腕の向きと高さ。
#[derive(Default)]
pub(crate) struct Towers {
    /// 点の id ごとの、腕の向き。
    arms: FnvHashMap<u64, Arms>,
    /// 電線を受ける点の (x, z) ごとの、足元に継ぎ足す段の数。
    sections: FnvHashMap<(i32, i32), usize>,
}

fn is_power_line(way: &ProcessedWay) -> bool {
    matches!(
        way.tags.get("power").map(String::as_str),
        Some("line" | "minor_line")
    )
}

fn is_tower(node: &ProcessedNode) -> bool {
    node.tags.get("power").map(String::as_str) == Some("tower")
}

fn span(from: &ProcessedNode, to: &ProcessedNode) -> (f64, f64) {
    (f64::from(to.x - from.x), f64::from(to.z - from.z))
}

impl Towers {
    /// 鉄塔ごとの腕の向きと高さを決める。`jp` は、外から取った建物の高さ。
    pub(crate) fn plan(
        elements: &[ProcessedElement],
        editor: &WorldEditor,
        scale: f64,
        jp: Option<&JpGeneration>,
    ) -> Self {
        let mut towers = Self {
            arms: Self::plan_arms(elements),
            sections: FnvHashMap::default(),
        };
        towers.raise_over_buildings(elements, editor, scale, jp);
        towers
    }

    /// 送電線から、鉄塔ごとの腕の向きを決める。線が曲がる所では、前後の線の間の向きにする。
    fn plan_arms(elements: &[ProcessedElement]) -> FnvHashMap<u64, Arms> {
        // 線の向きは前後を区別しないので、角度を2倍にして足す。
        let mut headings: FnvHashMap<u64, (f64, f64)> = FnvHashMap::default();
        for element in elements {
            let ProcessedElement::Way(way) = element else {
                continue;
            };
            if !is_power_line(way) {
                continue;
            }
            for pair in supports(way).windows(2) {
                let (dx, dz) = span(pair[0], pair[1]);
                let square = dx * dx + dz * dz;
                if square == 0.0 {
                    continue;
                }
                for node in pair.iter().filter(|n| is_tower(n)) {
                    let sum = headings.entry(node.id).or_default();
                    sum.0 += (dx * dx - dz * dz) / square;
                    sum.1 += 2.0 * dx * dz / square;
                }
            }
        }
        let arms = |(cos, sin): (f64, f64)| {
            let heading = sin.atan2(cos) / 2.0;
            Arms::across(heading.cos(), heading.sin())
        };
        headings.into_iter().map(|(id, h)| (id, arms(h))).collect()
    }

    /// 電線が建物に当たる所の鉄塔を、当たらなくなるまで高くする。
    fn raise_over_buildings(
        &mut self,
        elements: &[ProcessedElement],
        editor: &WorldEditor,
        scale: f64,
        jp: Option<&JpGeneration>,
    ) {
        let spans: Vec<(&ProcessedNode, &ProcessedNode)> = elements
            .iter()
            .filter_map(|element| match element {
                ProcessedElement::Way(way) if is_power_line(way) => Some(way),
                _ => None,
            })
            .flat_map(tower_spans)
            .collect();
        // 高さを変えても、電線の通る列は変わらない。
        let mut under = FnvHashSet::default();
        for &(a, b) in &spans {
            for (from, to) in self.wires(editor, a, b) {
                under.extend(columns(from, to));
            }
        }
        if under.is_empty() {
            return;
        }
        let roofs = roofs_under(&under, elements, editor, scale, jp);
        for (a, b) in spans {
            for wire in 0..2 * ARMS.len() {
                self.raise_wire(editor, (a, b), wire, &roofs);
            }
        }
    }

    /// 区間 `ends` の `wire` 本目の電線が、`roofs` の屋根の上を通るまで、両端の鉄塔を高くする。
    fn raise_wire(
        &mut self,
        editor: &WorldEditor,
        ends: (&ProcessedNode, &ProcessedNode),
        wire: usize,
        roofs: &FnvHashMap<(i32, i32), i32>,
    ) {
        let (from, to) = self.wires(editor, ends.0, ends.1)[wire];
        let mut roofs: Vec<Option<i32>> = columns(from, to)
            .map(|column| roofs.get(&column).copied())
            .collect();
        let last = roofs.len() - 1;
        if last == 0 {
            return;
        }
        let (dx, dz) = (f64::from(to.0 - from.0), f64::from(to.2 - from.2));
        let sag = power::max_sag(dx.hypot(dz));
        let free = vec![i32::MIN; roofs.len()];
        loop {
            let (from, to) = self.wires(editor, ends.0, ends.1)[wire];
            let heights = power::wire_heights(from.1, to.1, sag, &free);
            let short = |i: usize| roofs[i].map(|roof| roof + ROOF_CLEARANCE - heights[i]);
            let worst = (0..=last)
                .filter_map(|i| Some((short(i)?, i)))
                .max()
                .filter(|&(short, _)| short > 0);
            let Some((short, at)) = worst else {
                return;
            };
            if !self.raise_ends(ends, at as f64 / last as f64, short) {
                // どちらの鉄塔も届かない高い建物。よけられないので、今までどおり通す。
                roofs[at] = None;
            }
        }
    }

    /// 区間の `t`（0 が `ends.0`、1 が `ends.1`）の所で、電線を `short` マス上げる。建物が片方の鉄塔に
    /// 近ければその鉄塔だけを、真ん中のあたりなら両方を高くする。高くできなければ `false`。
    fn raise_ends(&mut self, (a, b): (&ProcessedNode, &ProcessedNode), t: f64, short: i32) -> bool {
        let short = f64::from(short);
        let near_a = vec![(a, short / (1.0 - t))];
        let near_b = vec![(b, short / t)];
        let choices = if t < 1.0 / 3.0 {
            [near_a, vec![(a, short), (b, short)]]
        } else if t > 2.0 / 3.0 {
            [near_b, vec![(a, short), (b, short)]]
        } else if t <= 0.5 {
            [vec![(a, short), (b, short)], near_a]
        } else {
            [vec![(a, short), (b, short)], near_b]
        };
        for choice in choices {
            let raised: Option<Vec<_>> = choice
                .into_iter()
                .map(|(node, by)| Some(((node.x, node.z), self.sections_for(node, by)?)))
                .collect();
            if let Some(raised) = raised {
                self.sections.extend(raised);
                return true;
            }
        }
        false
    }

    /// 点 `node` で電線を受ける高さを、今より `by` マス以上高くする段の数。
    fn sections_for(&self, node: &ProcessedNode, by: f64) -> Option<usize> {
        let target = f64::from(self.lift(node)) + by;
        (0..=MAX_SECTIONS).find(|&n| f64::from(lift_of(n)) >= target)
    }

    /// 点 `node` の鉄塔の、足元に継ぎ足すマス数。
    fn lift(&self, node: &ProcessedNode) -> i32 {
        let sections = self.sections.get(&(node.x, node.z));
        lift_of(sections.copied().unwrap_or(0))
    }

    /// 地図の点 `node` に鉄塔を建てる。
    pub(crate) fn place(&self, editor: &mut WorldEditor, node: &ProcessedNode) {
        let sections = self.sections.get(&(node.x, node.z)).copied().unwrap_or(0);
        place(editor, node.x, node.z, self.arms(node.id), sections);
    }

    /// 点 `id` の鉄塔の腕の向き。送電線が通っていなければ x の向き。
    fn arms(&self, id: u64) -> Arms {
        self.arms.get(&id).copied().unwrap_or(Arms::AlongX)
    }

    /// 電柱の `other` へ渡す電線を、鉄塔 `node` で受ける所。地面からの高さと、外側の電線の広がり。
    /// いちばん下の腕で受ける。腕が線の向きに出ていれば、塔に寄せる。鉄塔でなければ None。
    pub(crate) fn mount(&self, node: &ProcessedNode, other: &ProcessedNode) -> Option<(i32, i32)> {
        if !is_tower(node) {
            return None;
        }
        let (dx, dz) = span(node, other);
        let (tip, row) = ARMS[0];
        let across = self.arms(node.id) == Arms::across(dx, dz);
        Some((self.lift(node) + row - 1, if across { tip } else { 0 }))
    }

    /// 鉄塔を通る送電線の、電柱につながらない区間を張る。鉄塔を通らない線なら、何もせずに `false` を返す。
    pub(crate) fn string_line(
        &self,
        editor: &mut WorldEditor,
        way: &ProcessedWay,
        bridges: &BridgeSurfaceMap,
    ) -> bool {
        if !way.nodes.iter().any(is_tower) {
            return false;
        }
        for (a, b) in tower_spans(way) {
            for (from, to) in self.wires(editor, a, b) {
                string_wire(editor, from, to, bridges);
            }
        }
        true
    }

    /// `a` から `b` へ張る6本の電線の、両端。
    fn wires(&self, editor: &WorldEditor, a: &ProcessedNode, b: &ProcessedNode) -> [(End, End); 6] {
        let heading = span(a, b);
        let [from, to] = [a, b].map(|n| self.wire_ends(editor, n, heading));
        std::array::from_fn(|i| (from[i], to[i]))
    }

    /// `heading` へ進む線の、点 `node` での6本の電線の端。線の片側の3本、反対側の3本の順。
    /// 鉄塔でない点（地図の端で切れた所など）では、鉄塔があるときと同じ高さで受ける。
    fn wire_ends(
        &self,
        editor: &WorldEditor,
        node: &ProcessedNode,
        heading: (f64, f64),
    ) -> [End; 6] {
        let arms = if is_tower(node) {
            self.arms(node.id)
        } else {
            Arms::across(heading.0, heading.1)
        };
        // 腕の正の側が、線の右と左のどちらに来るか。両端でそろえて、電線を交差させない。
        let (ax, az) = arms.offset(1, 0);
        let right = heading.0 * f64::from(az) - heading.1 * f64::from(ax) >= 0.0;
        let first = if right { 1 } else { -1 };
        let foot = editor.get_ground_level(node.x, node.z) + 1;
        let lift = self.lift(node);
        std::array::from_fn(|i| {
            let side = if i < ARMS.len() { first } else { -first };
            let (tip, row) = ARMS[i % ARMS.len()];
            let (dx, dz) = arms.offset(side * tip, 0);
            // 碍子のすぐ下。
            (node.x + dx, foot + lift + row - 2, node.z + dz)
        })
    }
}

/// 電線を受ける点。電柱の付く線では、電柱と鉄塔の点だけを残す。
fn supports(way: &ProcessedWay) -> Vec<&ProcessedNode> {
    if way.nodes.iter().any(utility_poles::is_pole) {
        utility_poles::held(way)
    } else {
        way.nodes.iter().collect()
    }
}

/// 鉄塔を通る線の、電柱につながらない区間。鉄塔を通らない線なら空。
fn tower_spans(way: &ProcessedWay) -> Vec<(&ProcessedNode, &ProcessedNode)> {
    if !way.nodes.iter().any(is_tower) {
        return Vec::new();
    }
    supports(way)
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .filter(|(a, b)| !utility_poles::is_pole(a) && !utility_poles::is_pole(b))
        .filter(|(a, b)| span(a, b) != (0.0, 0.0))
        .collect()
}

/// 電線の端の (x, y, z)。
type End = (i32, i32, i32);

/// 電線が上を通る (x, z) の列。端から順。
fn columns(from: End, to: End) -> impl Iterator<Item = (i32, i32)> {
    bresenham_line(from.0, 0, from.2, to.0, 0, to.2)
        .into_iter()
        .map(|(x, _, z)| (x, z))
}

/// 電線の通る列 `under` のうち、建物が下にある列の、屋根の見込みの高さ。
fn roofs_under(
    under: &FnvHashSet<(i32, i32)>,
    elements: &[ProcessedElement],
    editor: &WorldEditor,
    scale: f64,
    jp: Option<&JpGeneration>,
) -> FnvHashMap<(i32, i32), i32> {
    let mut grid: FnvHashMap<(i32, i32), Vec<(i32, i32)>> = FnvHashMap::default();
    for &(x, z) in under {
        let square = (x.div_euclid(GRID), z.div_euclid(GRID));
        grid.entry(square).or_default().push((x, z));
    }
    let mut roofs: FnvHashMap<(i32, i32), i32> = FnvHashMap::default();
    let mut add = |nodes: &[ProcessedNode],
                   tags: &HashMap<String, String>,
                   seed: u64,
                   measured: Option<i32>| {
        let (xs, zs) = (nodes.iter().map(|n| n.x), nodes.iter().map(|n| n.z));
        let (Some(x0), Some(x1)) = (xs.clone().min(), xs.max()) else {
            return;
        };
        let (Some(z0), Some(z1)) = (zs.clone().min(), zs.max()) else {
            return;
        };
        let (x0, x1, z0, z1) = (x0 - EAVES, x1 + EAVES, z0 - EAVES, z1 + EAVES);
        let ring: Vec<(i32, i32)> = nodes.iter().map(|n| (n.x, n.z)).collect();
        let on = |x: i32, z: i32| {
            [(0, 0), (EAVES, 0), (-EAVES, 0), (0, EAVES), (0, -EAVES)]
                .iter()
                .any(|(dx, dz)| buildings::on_ring(&ring, x + dx, z + dz))
        };
        let covered: Vec<(i32, i32)> = (x0.div_euclid(GRID)..=x1.div_euclid(GRID))
            .flat_map(|gx| (z0.div_euclid(GRID)..=z1.div_euclid(GRID)).map(move |gz| (gx, gz)))
            .filter_map(|square| grid.get(&square))
            .flatten()
            .copied()
            .filter(|&(x, z)| (x0..=x1).contains(&x) && (z0..=z1).contains(&z) && on(x, z))
            .collect();
        if covered.is_empty() {
            return;
        }
        let guess = || {
            let metres = buildings::expected_height_m(tags, nodes, scale, seed)?;
            Some((metres * scale).ceil() as i32)
        };
        let Some(height) = measured.or_else(guess) else {
            return;
        };
        // 建物の床は、敷地のいちばん高い地面に合わせてある。
        let ground = nodes.iter().map(|n| editor.get_ground_level(n.x, n.z));
        let roof = ground.max().unwrap_or(0) + height;
        for column in covered {
            let top = roofs.entry(column).or_insert(roof);
            *top = roof.max(*top);
        }
    };
    let is_building = |tags: &HashMap<String, String>| {
        tags.contains_key("building") || tags.contains_key("building:part")
    };
    for element in elements {
        match element {
            ProcessedElement::Way(way) if is_building(&way.tags) => {
                let measured = jp.and_then(|jp| jp.external_building_height(way, scale));
                add(&way.nodes, &way.tags, way.id, measured.map(|(h, _)| h));
            }
            ProcessedElement::Relation(relation) if is_building(&relation.tags) => {
                let outer = |role: &ProcessedMemberRole| *role == ProcessedMemberRole::Outer;
                for member in relation.members.iter().filter(|m| outer(&m.role)) {
                    add(&member.way.nodes, &relation.tags, relation.id, None);
                }
            }
            _ => {}
        }
    }
    roofs
}

/// 両端のほかを上げて、となりとの段差を、できるだけ1マスまでにする。
fn smooth(heights: &mut [i32]) {
    let last = heights.len() - 1;
    for i in 1..last {
        heights[i] = heights[i].max(heights[i - 1] - 1);
    }
    for i in (1..last).rev() {
        heights[i] = heights[i].max(heights[i + 1] - 1);
    }
}

/// 電線を1本張る。
fn string_wire(editor: &mut WorldEditor, from: End, to: End, bridges: &BridgeSurfaceMap) {
    let (dx, dz) = (f64::from(to.0 - from.0), f64::from(to.2 - from.2));
    let chain = if dx.abs() >= dz.abs() {
        CHAIN_X
    } else {
        CHAIN_Z
    };
    let cells: Vec<Vec<(i32, i32)>> = columns(from, to).map(|column| vec![column]).collect();
    let sag = power::max_sag(dx.hypot(dz));
    let ends = (from.1, to.1);
    let clearance = power::TOWER_CLEARANCE;
    let mut heights = power::hang_wires(editor, bridges, &cells, ends, sag, clearance);
    smooth(&mut heights);
    let mut last = heights[0];
    for (cell, y) in cells.iter().zip(heights) {
        let (x, z) = cell[0];
        editor.set_block_absolute(chain, x, y, z, None, None);
        // 45度より急な線は、となりと2マス以上ずれるので、縦の鎖でつなぐ。
        for between in last.min(y) + 1..last.max(y) {
            editor.set_block_absolute(CHAIN_Y, x, between, z, None, None);
        }
        last = y;
    }
}

/// 鉄塔を1本。足元に `sections` 段を継ぎ足す。足元の高さは中心の地面に合わせ、低い側の柱だけを
/// 地面まで延ばす。
fn place(editor: &mut WorldEditor, x: i32, z: i32, arms: Arms, sections: usize) {
    let ground = editor.get_ground_level(x, z);
    let mut tower = Builder {
        editor,
        x,
        z,
        foot: ground + 1 + lift_of(sections),
        arms,
    };
    for tier in &TIERS {
        tower.tier(tier);
    }
    let mut half = TIERS[0].half;
    let mut base = 0;
    for (wider, height) in extensions(sections) {
        half = wider;
        base -= height;
        tower.extension(half, base, height);
    }
    for row in INNER_BARS {
        for (a, l) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            tower.set(with_props(IRON_BARS, &[]), a, row, l);
        }
    }
    for (tip, row) in ARMS {
        tower.arm(tip, row);
    }
    // てっぺんと、それを支える棒。
    tower.set(slab("bottom"), 0, PEAK, 0);
    for l in [-1, 1] {
        tower.set(with_props(IRON_BARS, &[]), 0, PEAK - 1, l);
    }
    tower.legs_to_ground(ground, half);
}

fn slab(half: &str) -> BlockWithProperties {
    with_props(SMOOTH_STONE_SLAB, &[("type", half)])
}

fn trapdoor(half: &str) -> BlockWithProperties {
    with_props(
        IRON_TRAPDOOR,
        &[("facing", "north"), ("half", half), ("open", "false")],
    )
}

struct Builder<'a, 'w> {
    editor: &'a mut WorldEditor<'w>,
    x: i32,
    z: i32,
    /// 行 0 の高さ。
    foot: i32,
    arms: Arms,
}

impl Builder<'_, '_> {
    /// 腕の向きに `a`、線の向きに `l`、行 `row` のマスに置く。
    fn set(&mut self, block: BlockWithProperties, a: i32, row: i32, l: i32) {
        let (dx, dz) = self.arms.offset(a, l);
        let (x, y, z) = (self.x + dx, self.foot + row, self.z + dz);
        self.editor
            .set_block_with_properties_absolute(block, x, y, z, None, None);
    }

    fn facing(&self, a: i32, l: i32) -> &'static str {
        facing_name(self.arms.offset(a, l))
    }

    /// 足元に継ぎ足す1段。柱から面の真ん中へ寄る筋交いと、いちばん上に渡す梁。高さが `half` を
    /// こえる分は、筋交いがまた柱へ戻る。
    fn extension(&mut self, half: i32, base: i32, legs: i32) {
        let rows: Vec<String> = (0..legs)
            .map(|row| {
                let brace = row.min(2 * half - 1 - row);
                let beam = if row == legs - 1 { '_' } else { '.' };
                let cell = |u| if u == brace { '|' } else { beam };
                (0..half).map(cell).collect()
            })
            .collect();
        self.tier(&Tier {
            half,
            base,
            legs,
            first: base,
            rows: &rows.iter().map(String::as_str).collect::<Vec<_>>(),
        });
    }

    fn tier(&mut self, tier: &Tier) {
        let half = tier.half;
        let pattern = |row: i32| {
            let index = usize::try_from(row - tier.first).ok()?;
            tier.rows.get(index).map(|cells| cells.as_bytes())
        };
        // 柱。となりの鉄格子とつなぐ。
        for row in tier.base..tier.base + tier.legs {
            for (sa, sl) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                let mut props = vec![("up", "true")];
                if pattern(row).is_some_and(|cells| cells[0] == b'|') {
                    props.push((self.facing(-sa, 0), "low"));
                    props.push((self.facing(0, -sl), "low"));
                }
                let leg = with_props(ANDESITE_WALL, &props);
                self.set(leg, sa * half, row, sl * half);
            }
        }
        for (row, cells) in (tier.first..).zip(tier.rows) {
            for u in 1 - half..half {
                let cell = cells.as_bytes()[(half - 1 - u.abs()) as usize];
                for side in [-half, half] {
                    self.panel(cell, tier, row, (u, side), true);
                    self.panel(cell, tier, row, (side, u), false);
                }
            }
        }
    }

    /// 面の1マス。`along_arms` は、面が腕の向きに延びているか。
    fn panel(&mut self, cell: u8, tier: &Tier, row: i32, (a, l): (i32, i32), along_arms: bool) {
        let block = match cell {
            b'|' => {
                let u = if along_arms { a } else { l };
                let joined: Vec<(&str, &str)> = [-1, 1]
                    .into_iter()
                    .filter(|s| tier.has_leg(row) && u + s == s * tier.half)
                    .map(|s| if along_arms { (s, 0) } else { (0, s) })
                    .map(|(da, dl)| (self.facing(da, dl), "true"))
                    .collect();
                with_props(IRON_BARS, &joined)
            }
            b':' => BlockWithProperties::simple(CHAIN_Y),
            b'-' => BlockWithProperties::simple(if along_arms == (self.arms == Arms::AlongX) {
                CHAIN_X
            } else {
                CHAIN_Z
            }),
            b'_' => trapdoor("bottom"),
            b'^' => trapdoor("top"),
            b'b' => slab("bottom"),
            b't' => slab("top"),
            _ => return,
        };
        self.set(block, a, row, l);
    }

    /// 左右の腕。先から塔へ、半マスずつ上がる。下は、2本の柱から先へV字に寄せたトラップドアと、
    /// その間の鎖。先に碍子が付く。
    fn arm(&mut self, tip: i32, row: i32) {
        // いちばん上の腕は、柱の間を通っててっぺんまで続く。
        let inner = if row + 2 == PEAK { 1 } else { 2 };
        for side in [-1, 1] {
            for a in inner..=tip {
                let step = tip - a;
                let half = if step % 2 == 0 { "bottom" } else { "top" };
                self.set(slab(half), side * a, row + step / 2, 0);
            }
            for a in 2..=3 {
                for l in [-1, 1] {
                    self.set(trapdoor("top"), side * a, row - 1, l);
                }
                let (dx, _) = self.arms.offset(1, 0);
                let chain = if dx != 0 { CHAIN_X } else { CHAIN_Z };
                self.set(BlockWithProperties::simple(chain), side * a, row - 1, 0);
            }
            for a in 4..tip {
                self.set(trapdoor("top"), side * a, row - 1, 0);
            }
            let insulator = BlockWithProperties::simple(NETHER_BRICK_FENCE);
            self.set(insulator, side * tip, row - 1, 0);
        }
    }

    fn legs_to_ground(&mut self, ground: i32, half: i32) {
        for (a, l) in [(-half, -half), (-half, half), (half, -half), (half, half)] {
            let (dx, dz) = self.arms.offset(a, l);
            let low = self.editor.get_ground_level(self.x + dx, self.z + dz);
            for y in low + 1..=ground {
                let leg = with_props(ANDESITE_WALL, &[("up", "true")]);
                self.set(leg, a, y - self.foot, l);
            }
        }
    }
}

#[cfg(test)]
mod tests;
