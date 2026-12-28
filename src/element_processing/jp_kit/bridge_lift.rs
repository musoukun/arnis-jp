//! arnis-jp: 歩道橋につながるエレベーターを建てる。
//!
//! 地図の `highway=elevator` のうち、橋の線の上にある点が対象。ボタンで階を選ぶと、かごがゆっくり上下する。
//! かごと扉は [`super::lift_car`]、動かすのはデータパックの `lift_jp`。1階の口には [`lift_entrance`] を付ける。
//! 塔は幅6で、左右の壁は1枚ずつ。間の4マスが全部かごの幅になる。
//!
//! 1. [`plan`] が、橋の縁の外で、塔が建つ空き地と向きをさがす。無ければ建てない
//! 2. [`render`] が、橋の縁に乗り場の床を足し、手すりに口を開けて塔を建てる

use super::lift_car::LiftCar;
use super::lift_entrance::{self, LiftEntrance, LEFT, RIGHT};
use crate::block_definitions::*;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::element_processing::bridges::{is_bridge_way, lays_deck, BridgeSurfaceMap};
use crate::element_processing::stations::{ground_at, put_with, Xz};
use crate::element_processing::structure_kit::with_props;
use crate::floodfill_cache::CoordinateBitmap;
use crate::osm_parser::{ProcessedElement, ProcessedNode};
use crate::world_editor::WorldEditor;
use fnv::FnvHashSet;

/// 橋の縁から塔の前の壁までの、乗り場の奥行き。この下に1階の入り口が入る。
const LANDING: i32 = lift_entrance::DEPTH;
/// 前の壁、縦穴3マス、奥の壁。
const DEPTH: i32 = 5;
/// 各階の口の高さ。かごの天井までの高さと同じ。
const OPENING: i32 = 3;
/// 橋の床が地面からこれより低ければ、階段で足りる。高すぎるものは地図の誤り。
const RISE: std::ops::RangeInclusive<i32> = 5..=60;
/// 点から橋の床をさがす距離と、床を横切って縁まで進む距離。
const DECK_REACH: i32 = 6;
const ACROSS: i32 = 16;
/// 点から横へずらしてよいマス数。
const SHIFT: i32 = 6;
const DIRS: [Xz; 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// 塔を建ててよいかを見るもの。
pub(crate) struct Site<'a> {
    pub(crate) editor: &'a WorldEditor<'a>,
    pub(crate) xzbbox: &'a XZBBox,
    pub(crate) bridges: &'a BridgeSurfaceMap,
    pub(crate) building_footprints: &'a CoordinateBitmap,
    pub(crate) road_mask: &'a CoordinateBitmap,
    pub(crate) tunnel_footprint: &'a CoordinateBitmap,
    /// 地下鉄の入り口など、先に場所を取っている物。
    pub(crate) taken: &'a dyn Fn(i32, i32) -> bool,
}

/// 建てるエレベーター1基。(j, l) は、橋の縁から外へ j、外を向いて右へ l。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BridgeLift {
    /// 橋の縁のすぐ外、塔の列0のマス。真ん中は列 -1 との境目。
    front: Xz,
    /// 橋から外へ。
    e: Xz,
    /// 1階の床の高さと、橋の床の高さ。
    street: i32,
    deck: i32,
    /// 橋とつながる列。ほかの列には手すりを付ける。
    joined: Vec<i32>,
}

impl BridgeLift {
    fn at(&self, j: i32, l: i32) -> Xz {
        cell(self.front, self.e, j, l)
    }

    /// 前の壁の位置。
    const WALL: i32 = LANDING;
    const BACK: i32 = LANDING + DEPTH - 1;

    fn car(&self, number: i32) -> LiftCar {
        // 縦穴の奥行きの真ん中。横は、列 -1 と 0 の境目。
        let (x, z) = self.at(Self::WALL + 2, 0);
        let q = (-self.e.1, self.e.0);
        let middle = |c: i32, q: i32| f64::from(c) + 0.5 - 0.5 * f64::from(q);
        LiftCar {
            number,
            centre: (middle(x, q.0), middle(z, q.1)),
            out: (-self.e.0, -self.e.1),
            floors: vec![self.street + 1, self.deck + 1],
        }
    }
}

fn cell(front: Xz, e: Xz, j: i32, l: i32) -> Xz {
    // 外を向いて右。
    let q = (-e.1, e.0);
    (front.0 + e.0 * j + q.0 * l, front.1 + e.1 * j + q.1 * l)
}

fn is_lift(node: &ProcessedNode) -> bool {
    node.tags.get("highway").map(String::as_str) == Some("elevator")
}

/// 橋の線の上にあるエレベーターの点。
fn bridge_lifts(elements: &[ProcessedElement]) -> Vec<(u64, Xz)> {
    let mut seen = FnvHashSet::default();
    let marked: FnvHashSet<u64> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Node(n) if is_lift(n) => Some(n.id),
            _ => None,
        })
        .collect();
    let mut out: Vec<(u64, Xz)> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(w)
                if w.tags.contains_key("highway") && is_bridge_way(w) && lays_deck(w) =>
            {
                Some(&w.nodes)
            }
            _ => None,
        })
        .flatten()
        .filter(|n| (marked.contains(&n.id) || is_lift(n)) && seen.insert(n.id))
        .map(|n| (n.id, (n.x, n.z)))
        .collect();
    out.sort_unstable();
    out
}

/// 歩道橋へ上がるエレベーターの点。地下鉄の入り口の塔は、この点には建てない。
pub(crate) fn bridge_lift_nodes(elements: &[ProcessedElement]) -> FnvHashSet<u64> {
    bridge_lifts(elements)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

pub(crate) fn plan(elements: &[ProcessedElement], site: &Site<'_>, scale: f64) -> Vec<BridgeLift> {
    let mut lifts: Vec<BridgeLift> = Vec::new();
    let reach = (f64::from(DECK_REACH) * scale.max(1.0)).round() as i32;
    for (_, node) in bridge_lifts(elements) {
        let mut built: FnvHashSet<Xz> = FnvHashSet::default();
        for lift in &lifts {
            built.extend(footprint(lift.front, lift.e));
        }
        if let Some(lift) = place(node, site, reach, &built) {
            lifts.push(lift);
        }
    }
    lifts
}

/// 乗り場と塔が使うマス。
fn footprint(front: Xz, e: Xz) -> impl Iterator<Item = Xz> {
    (0..=BridgeLift::BACK).flat_map(move |j| (LEFT..=RIGHT).map(move |l| cell(front, e, j, l)))
}

/// 点に一番近い、塔の建つ場所。
fn place(node: Xz, site: &Site<'_>, reach: i32, built: &FnvHashSet<Xz>) -> Option<BridgeLift> {
    let (start, deck) = site.bridges.nearest_deck_cell(node.0, node.1, reach)?;
    let mut best: Option<(i32, BridgeLift)> = None;
    for e in DIRS {
        for shift in -SHIFT..=SHIFT {
            let from = cell(start, e, 0, shift);
            if !site.bridges.deck_near(from.0, from.1, deck, 0) {
                continue;
            }
            // 床と手すりを横切って、縁のすぐ外まで。
            let Some(out) = (1..=ACROSS).find(|&j| {
                let c = cell(from, e, j, 0);
                !site.bridges.keeps_clear(c.0, c.1)
            }) else {
                continue;
            };
            let front = cell(from, e, out, 0);
            let middle = cell(front, e, BridgeLift::WALL, 0);
            let cost = (middle.0 - node.0).abs() + (middle.1 - node.1).abs();
            if best.as_ref().is_some_and(|(b, _)| *b <= cost) {
                continue;
            }
            if let Some(lift) = fits(front, e, deck, site, built) {
                best = Some((cost, lift));
            }
        }
    }
    best.map(|(_, lift)| lift)
}

fn fits(
    front: Xz,
    e: Xz,
    deck: i32,
    site: &Site<'_>,
    built: &FnvHashSet<Xz>,
) -> Option<BridgeLift> {
    let clear = |(x, z): Xz| {
        site.xzbbox.contains(&XZPoint::new(x, z))
            && !site.building_footprints.contains(x, z)
            && !site.bridges.keeps_clear(x, z)
            && !site.editor.water_at(x, z)
            && !(site.taken)(x, z)
            && !built.contains(&(x, z))
    };
    if !footprint(front, e).all(clear) {
        return None;
    }
    // 1階の入り口と塔は、道路と地下の口を避ける。
    let stands =
        |(x, z): Xz| !site.road_mask.contains(x, z) && !site.tunnel_footprint.contains(x, z);
    let tower: Vec<Xz> = footprint(front, e).collect();
    if !tower.iter().all(|&c| stands(c)) {
        return None;
    }
    // 1階の床は一番高い所に合わせる。1段より大きい段差があると、口から入れない。
    let levels = || tower.iter().map(|&(x, z)| ground_at(site.editor, x, z));
    let (low, street) = (levels().min()?, levels().max()?);
    if street - low > 1 || !RISE.contains(&(deck - street)) {
        return None;
    }
    // 橋の床か、床に続く手すりに接している列。
    let joined: Vec<i32> = (LEFT + 1..RIGHT)
        .filter(|&l| {
            let next = |j: i32| cell(front, e, j, l);
            let (edge, inner) = (next(-1), next(-2));
            let floor = |c: Xz| {
                site.bridges.deck_near(c.0, c.1, deck, 0)
                    && site.bridges.curb_at(c.0, c.1).is_none()
            };
            floor(edge) || (site.bridges.curb_at(edge.0, edge.1).is_some() && floor(inner))
        })
        .collect();
    // 一人が通れる幅では狭いので、2列はつながる所に建てる。
    joined
        .windows(2)
        .any(|w| w[1] == w[0] + 1)
        .then_some(BridgeLift {
            front,
            e,
            street,
            deck,
            joined,
        })
}

/// 乗り場と塔を建てる。タイルの外のマスは、となりのタイルが同じ計画から建てる。
/// `number` は街の中で何番目のエレベーターか。1から。
pub(crate) fn render(editor: &mut WorldEditor, lift: &BridgeLift, number: i32) {
    let (street, deck) = (lift.street, lift.deck);
    let mut set = |j: i32, l: i32, y: i32, block: BlockWithProperties| {
        let (x, z) = lift.at(j, l);
        if editor.in_bounds(x, z) {
            put_with(editor, block, x, y, z);
        }
    };
    let plain = |b: Block| BlockWithProperties::simple(b);

    // 橋の縁。つながる列だけ手すりを外す。
    for &l in &lift.joined {
        set(-1, l, deck, plain(SMOOTH_STONE));
        for y in deck + 1..=deck + OPENING {
            set(-1, l, y, plain(AIR));
        }
    }
    // 乗り場。下は1階の口の前なので空けておく。
    let side = |l: i32| l == LEFT || l == RIGHT;
    for j in 0..LANDING {
        for l in LEFT..=RIGHT {
            for y in street + 1..deck {
                set(j, l, y, plain(AIR));
            }
            set(j, l, deck, plain(SMOOTH_STONE));
            let edge = side(l) || (j == 0 && !lift.joined.contains(&l));
            for y in deck + 1..=deck + OPENING {
                let rail = edge && y == deck + 1;
                set(j, l, y, plain(if rail { STONE_BRICK_WALL } else { AIR }));
            }
            set(j, l, deck + OPENING + 1, plain(SMOOTH_STONE));
        }
    }
    // 塔。橋の床から上はガラスで囲む。
    for j in BridgeLift::WALL..=BridgeLift::BACK {
        for l in LEFT..=RIGHT {
            for y in street - 1..=street {
                set(j, l, y, plain(SMOOTH_STONE));
            }
            let shaft = j > BridgeLift::WALL && j < BridgeLift::BACK && !side(l);
            for y in street + 1..=deck + OPENING {
                let up = if y > deck { y - deck } else { y - street };
                let block = if shaft {
                    with_props(LIGHT, &[("level", "9")])
                } else if j == BridgeLift::WALL && !side(l) && y != deck && up <= OPENING {
                    // 扉のマスはバリアで閉じておき、データパックが開け閉めする。
                    plain(if l == -1 || l == 0 {
                        BARRIER
                    } else {
                        IRON_BLOCK
                    })
                } else if j == BridgeLift::WALL && !side(l) && y == street + OPENING + 1 {
                    plain(WHITE_CONCRETE)
                } else if y == deck {
                    plain(SMOOTH_STONE)
                } else if y < deck {
                    plain(LIGHT_GRAY_CONCRETE)
                } else {
                    plain(GLASS)
                };
                set(j, l, y, block);
            }
            set(j, l, deck + OPENING + 1, plain(SMOOTH_STONE));
        }
    }
    // 乗り場の屋根の明かり。
    for l in [-1, 0] {
        set(1, l, deck + OPENING + 1, plain(SEA_LANTERN));
    }
    lift_entrance::render(
        editor,
        &LiftEntrance {
            front: lift.front,
            e: lift.e,
            street,
        },
    );
    lift.car(number).render(editor);
}

#[cfg(test)]
mod tests;
