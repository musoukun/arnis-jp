//! arnis-jp: 日本の送電鉄塔（`power=tower`）と、そこに架かる送電線。
//!
//! 形は作例の動画「Minecraft Transmission Tower Power Line Tutorial」
//! （<https://www.youtube.com/watch?v=qT8IHJbHroE>）を手本にした。高さは36マス。安山岩の塀の柱を、
//! 上へ行くほど内側へ寄せて5段（4・6・7・6・11マス）に積み、間を鉄のトラップドア・鉄格子・鎖で組む。
//! いちばん上の段に、ハーフブロックの腕を左右3本ずつ出し、先の碍子（ネザーレンガのフェンス）から
//! 電線を下げる。
//!
//! 置く場所は upstream と同じ（地図の `power=tower`）。腕は、架かる送電線と直角の向きに出す。

use crate::block_definitions::*;
use crate::bresenham::bresenham_line;
use crate::element_processing::bridges::BridgeSurfaceMap;
use crate::element_processing::power;
use crate::element_processing::structure_kit::{facing_name, with_props};
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
use crate::world_editor::WorldEditor;
use fnv::FnvHashMap;

/// 塔の1段。四隅に柱が立ち、4つの面は同じ模様になる。
struct Tier {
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
    rows: &'static [&'static str],
}

impl Tier {
    fn has_leg(&self, row: i32) -> bool {
        (self.base..self.base + self.legs).contains(&row)
    }
}

const TIERS: [Tier; 5] = [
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

/// 地図の鉄塔の点ごとの、腕の向き。
#[derive(Default)]
pub(crate) struct Towers(FnvHashMap<u64, Arms>);

fn is_tower(node: &ProcessedNode) -> bool {
    node.tags.get("power").map(String::as_str) == Some("tower")
}

fn span(from: &ProcessedNode, to: &ProcessedNode) -> (f64, f64) {
    (f64::from(to.x - from.x), f64::from(to.z - from.z))
}

impl Towers {
    /// 送電線から、鉄塔ごとの腕の向きを決める。線が曲がる所では、前後の線の間の向きにする。
    pub(crate) fn plan(elements: &[ProcessedElement]) -> Self {
        // 線の向きは前後を区別しないので、角度を2倍にして足す。
        let mut headings: FnvHashMap<u64, (f64, f64)> = FnvHashMap::default();
        for element in elements {
            let ProcessedElement::Way(way) = element else {
                continue;
            };
            if !matches!(
                way.tags.get("power").map(String::as_str),
                Some("line" | "minor_line")
            ) {
                continue;
            }
            for pair in way.nodes.windows(2) {
                let (dx, dz) = span(&pair[0], &pair[1]);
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
        Self(headings.into_iter().map(|(id, h)| (id, arms(h))).collect())
    }

    /// 点 `id` の鉄塔の腕の向き。送電線が通っていなければ x の向き。
    pub(crate) fn arms(&self, id: u64) -> Arms {
        self.0.get(&id).copied().unwrap_or(Arms::AlongX)
    }

    /// 鉄塔を通る送電線を張る。鉄塔を通らない線なら、何もせずに `false` を返す。
    pub(crate) fn string_line(
        &self,
        editor: &mut WorldEditor,
        way: &ProcessedWay,
        bridges: &BridgeSurfaceMap,
    ) -> bool {
        if !way.nodes.iter().any(is_tower) {
            return false;
        }
        for pair in way.nodes.windows(2) {
            let heading = span(&pair[0], &pair[1]);
            if heading == (0.0, 0.0) {
                continue;
            }
            let ends = [&pair[0], &pair[1]].map(|n| self.wire_ends(editor, n, heading));
            for (&from, &to) in ends[0].iter().zip(&ends[1]) {
                // 電柱のように低い所で受ける線は、受けた高さより下をあける。
                let held = |n: &ProcessedNode, y: i32| y - editor.get_ground_level(n.x, n.z) - 1;
                let clearance = held(&pair[0], from.1)
                    .min(held(&pair[1], to.1))
                    .min(power::TOWER_CLEARANCE);
                string_wire(editor, from, to, bridges, clearance);
            }
        }
        true
    }

    /// `heading` へ進む線の、点 `node` での6本の電線の端。線の片側の3本、反対側の3本の順。
    /// 鉄塔でない点（地図の端で切れた所など）では、鉄塔があるときと同じ高さで受ける。
    fn wire_ends(
        &self,
        editor: &WorldEditor,
        node: &ProcessedNode,
        heading: (f64, f64),
    ) -> [(i32, i32, i32); 6] {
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
        let pole = power::pole_mount(&node.tags);
        std::array::from_fn(|i| {
            let side = if i < ARMS.len() { first } else { -first };
            let (tip, row) = ARMS[i % ARMS.len()];
            let (reach, y) = match pole {
                Some((height, spread)) => (spread, foot - 1 + height),
                // 碍子のすぐ下。
                None => (tip, foot + row - 2),
            };
            let (dx, dz) = arms.offset(side * reach, 0);
            (node.x + dx, y, node.z + dz)
        })
    }
}

/// 電線を1本張る。
fn string_wire(
    editor: &mut WorldEditor,
    from: (i32, i32, i32),
    to: (i32, i32, i32),
    bridges: &BridgeSurfaceMap,
    clearance: i32,
) {
    let (dx, dz) = (f64::from(to.0 - from.0), f64::from(to.2 - from.2));
    let chain = if dx.abs() >= dz.abs() {
        CHAIN_X
    } else {
        CHAIN_Z
    };
    let cells: Vec<Vec<(i32, i32)>> = bresenham_line(from.0, 0, from.2, to.0, 0, to.2)
        .into_iter()
        .map(|(x, _, z)| vec![(x, z)])
        .collect();
    let distance = dx.hypot(dz);
    let heights = power::hang_wires(editor, bridges, &cells, (from.1, to.1), distance, clearance);
    for (cell, y) in cells.iter().zip(heights) {
        let (x, z) = cell[0];
        editor.set_block_absolute(chain, x, y, z, None, None);
    }
}

/// 鉄塔を1本。足元の高さは中心の地面に合わせ、低い側の柱だけを地面まで延ばす。
pub(crate) fn place(editor: &mut WorldEditor, x: i32, z: i32, arms: Arms) {
    let ground = editor.get_ground_level(x, z);
    let mut tower = Builder {
        editor,
        x,
        z,
        foot: ground + 1,
        arms,
    };
    for tier in &TIERS {
        tower.tier(tier);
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
    tower.legs_to_ground(ground);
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

    fn legs_to_ground(&mut self, ground: i32) {
        let half = TIERS[0].half;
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
