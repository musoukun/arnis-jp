//! arnis-jp: 日本の地下鉄の入り口（歩道にある小さな上屋と、エレベーターの塔）を建てる。
//!
//! 入り口は OSM の点 `railway=subway_entrance` と `highway=elevator` で分かる。日本ではその点の上に、
//! 上屋の外形が小さな建物（`building=roof` / `yes`、10〜100 m² ほど）として描かれていることが多い。
//! そのまま建てると窓と木の扉が付いた普通の家になるので、建物の代わりに入り口の型を置く。
//!
//! 1. [`plan`] が、点と小さな建物から [`Kiosk`]（位置・向き・大きさ・型）を決める
//! 2. 駅の処理（stations.rs）が、地下のホームまで階段をつなげられるかを試す。つながれば階段はそちらが掘る
//! 3. [`render`] が、地上の上屋を建てる。つながらなかった入り口は、途中の踊り場までの階段も掘る

use super::connected_blocks::place_connected;
use super::stations::{
    bbox_of, facing_of, ground_at, put, put_with, ring_cells, slab, stairs, void, Frame,
    StationInputs, StationVoid, Xz,
};
use super::structure_kit::{axis_of, facing_name, mix, with_props};
use super::tunnel_grade::lowest_floor;
use crate::block_definitions::*;
use crate::coordinate_system::cartesian::XZPoint;
use crate::decals::DecalKey;
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use fnv::FnvHashSet;
use std::collections::HashMap;
use std::path::Path;

/// これより大きい建物は上屋ではなく、入り口が中にあるビル（m²）。
const LOT_MAX_M2: f64 = 100.0;
/// 上屋を建てる最小の縮尺。これより小さいと、幅5の上屋が歩道に収まらない。
pub(crate) const MIN_SCALE: f64 = 0.8;
/// 小さな建物のうち、上屋の外形にこの割合より多く重なるものは、同じ上屋を別のデータが描いたもの。
const SAME_LOT: f64 = 0.4;
/// エレベーターを地下鉄のものとみなす、入り口からの距離（m）。
const ELEVATOR_REACH_M: f64 = 60.0;
/// 駅名を借りる駅までの距離（m）。
const STATION_REACH_M: f64 = 400.0;
/// 敷地がふさがっているときに、上屋をずらしてよいブロック数。
const NUDGE: i32 = 4;
/// 自分で掘る階段の段数。下にトンネルやホールがあれば浅くする。
const STEPS: i32 = 6;
pub(crate) const STEPS_OVER_TUNNEL: i32 = 2;
/// 建物の外形が無い入り口の、上屋の長さ。
const FREE_LEN: i32 = 9;
/// エレベーターの扉の前が開けているかを見る距離（ブロック）。
const LIFT_VIEW: i32 = 12;
/// 看板の帯の高さ（歩道から数えて）。その1つ上が屋根。
const BAND: i32 = 4;

/// 入り口の型。元にした実物を書いておく。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    /// 平らな屋根を柱で受け、低い塀に手すり、屋根の上に標識の柱（大阪メトロ なかもず駅1番）。
    Canopy,
    /// 石張りの箱に横長の窓、正面の上に光る看板の箱（東京メトロ 茅場町駅）。
    Stone,
    /// 金属の枠にガラス張り、斜めの桟、奥へ下がる屋根（東京メトロ 日本橋駅 A13）。
    Glass,
    /// 角を落とした金属の塔に両開きの扉（大阪メトロ なかもず駅のエレベーター）。
    Elevator,
}

/// 地上に建てる入り口1つ。(j, l) は、正面から奥へ j、奥を向いて右へ l。
#[derive(Clone, Debug)]
pub(crate) struct Kiosk {
    pub(crate) node: u64,
    pub(crate) style: Style,
    /// 正面の列の真ん中。
    pub(crate) front: Xz,
    /// 奥へ（階段を下りる向き）。
    pub(crate) e: Xz,
    /// 奥を向いて右へ。
    pub(crate) q: Xz,
    /// 真ん中から側面の壁まで。
    pub(crate) half: i32,
    pub(crate) len: i32,
    pub(crate) street: i32,
    /// 自分で掘る階段の段数。0 なら掘らない（駅が掘った、またはエレベーター）。
    pub(crate) steps: i32,
    /// 駅が地下のホームまでの階段を掘った。
    pub(crate) linked: bool,
    /// 建て替える建物のマス。
    pub(crate) lot: FnvHashSet<Xz>,
    pub(crate) ways: Vec<u64>,
    /// 駅名と出口の番号。
    label: Vec<String>,
}

fn right_of(e: Xz) -> Xz {
    (-e.1, e.0)
}

impl Kiosk {
    pub(crate) fn at(&self, j: i32, l: i32) -> Xz {
        (
            self.front.0 + self.e.0 * j + self.q.0 * l,
            self.front.1 + self.e.1 * j + self.q.1 * l,
        )
    }

    /// 上屋のマス。
    pub(crate) fn cells(&self) -> impl Iterator<Item = Xz> + '_ {
        (0..self.len).flat_map(move |j| (-self.half..=self.half).map(move |l| self.at(j, l)))
    }

    /// 上屋と、正面の点字ブロックの列。地面を平らにし、木を生やさない範囲。
    pub(crate) fn ground_cells(&self) -> impl Iterator<Item = Xz> + '_ {
        self.cells()
            .chain((-self.half..=self.half).map(move |l| self.at(-1, l)))
    }

    /// 軒と看板まで含めた範囲。
    pub(crate) fn bbox(&self) -> (i32, i32, i32, i32) {
        let (a, b) = (
            self.at(-2, -self.half - 1),
            self.at(self.len, self.half + 1),
        );
        bbox_of([a, b].into_iter())
    }

    /// 駅が地下まで階段を掘った。上屋をその階段（幅5）に合わせる。
    pub(crate) fn link(&mut self, front: Xz, e: Xz, street: i32) {
        self.front = front;
        self.e = e;
        self.q = right_of(e);
        self.half = 2;
        self.street = street;
        self.steps = 0;
        self.linked = true;
    }

    /// 駅の階段を試す位置。上屋の中に収まるものだけ。
    pub(crate) fn flights(&self) -> Vec<(Xz, Xz, Xz)> {
        if self.style == Style::Elevator {
            return Vec::new();
        }
        let slack = self.half - 2;
        let mut out: Vec<(Xz, Xz, Xz)> = (-slack..=slack)
            .map(|l| (self.e, self.q, self.at(0, l)))
            .collect();
        out.sort_by_key(|(_, _, c)| (c.0 - self.front.0).abs() + (c.1 - self.front.1).abs());
        out
    }
}

fn is(tags: &HashMap<String, String>, key: &str, value: &str) -> bool {
    tags.get(key).is_some_and(|v| v == value)
}

/// 入り口の点。`true` はエレベーター。
fn entrance_kind(node: &ProcessedNode) -> Option<bool> {
    let entrance = is(&node.tags, "railway", "subway_entrance");
    let elevator = is(&node.tags, "highway", "elevator");
    (entrance || elevator).then_some(elevator)
}

/// 階段と、地上の歩道橋だけをつなぐエレベーターか（地下の階が書かれていない）。
fn above_ground_only(tags: &HashMap<String, String>) -> bool {
    tags.get("level")
        .is_some_and(|v| !v.split(';').any(|l| l.trim().starts_with('-')))
}

fn near(a: &ProcessedNode, b: &ProcessedNode, reach: f64) -> bool {
    f64::from(a.x - b.x).hypot(f64::from(a.z - b.z)) <= reach
}

/// 地図の中の、地下鉄の入り口とエレベーター。
pub(crate) fn entrance_nodes(
    elements: &[ProcessedElement],
    scale: f64,
) -> Vec<(&ProcessedNode, bool)> {
    let all: Vec<(&ProcessedNode, bool)> = elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Node(n) => entrance_kind(n).map(|k| (n, k)),
            _ => None,
        })
        .collect();
    let entrances: Vec<&ProcessedNode> = all
        .iter()
        .filter(|(n, _)| is(&n.tags, "railway", "subway_entrance"))
        .map(|(n, _)| *n)
        .collect();
    all.iter()
        .filter(|(n, _)| {
            is(&n.tags, "railway", "subway_entrance")
                || (!above_ground_only(&n.tags)
                    && entrances
                        .iter()
                        .any(|e| near(n, e, ELEVATOR_REACH_M * scale)))
        })
        .copied()
        .collect()
}

/// 上屋かもしれない小さな建物。
struct Hut {
    way: u64,
    roof: bool,
    cells: FnvHashSet<Xz>,
}

/// 入り口のそばにある小さな建物。店や、地下の建物は入れない。
fn huts(elements: &[ProcessedElement], nodes: &[(&ProcessedNode, bool)], scale: f64) -> Vec<Hut> {
    let max_cells = (LOT_MAX_M2 * scale * scale) as usize;
    elements
        .iter()
        .filter_map(|e| match e {
            ProcessedElement::Way(w) if w.tags.contains_key("building") => Some(w),
            _ => None,
        })
        .filter(|w| {
            !["shop", "amenity", "office", "tourism"]
                .iter()
                .any(|k| w.tags.contains_key(*k))
                && !is(&w.tags, "location", "underground")
                && !w.tags.get("layer").is_some_and(|l| l.starts_with('-'))
        })
        .filter(|w| {
            let (x0, z0, x1, z1) = bbox_of(w.nodes.iter().map(|n| (n.x, n.z)));
            let size = i64::from(x1 - x0) * i64::from(z1 - z0);
            size <= 4 * max_cells as i64
                && nodes.iter().any(|(n, _)| {
                    n.x >= x0 - 20 && n.x <= x1 + 20 && n.z >= z0 - 20 && n.z <= z1 + 20
                })
        })
        .filter_map(|w| {
            let ring: Vec<Xz> = w.nodes.iter().map(|n| (n.x, n.z)).collect();
            let cells: FnvHashSet<Xz> = ring_cells(&ring, None).into_iter().collect();
            (cells.len() >= 4 && cells.len() <= max_cells).then(|| Hut {
                way: w.id,
                roof: is(&w.tags, "building", "roof"),
                cells,
            })
        })
        .collect()
}

/// 入り口の点が載っている上屋。点が屋根の縁から少し外れていても、屋根なら選ぶ。
fn host<'h>(huts: &'h [Hut], node: &ProcessedNode) -> Option<&'h Hut> {
    let on = |h: &&Hut, r: i32| {
        (-r..=r).any(|dx| (-r..=r).any(|dz| h.cells.contains(&(node.x + dx, node.z + dz))))
    };
    huts.iter()
        .filter(|h| on(h, 0) || (h.roof && on(h, 2)))
        .min_by_key(|h| (!on(h, 0), !h.roof, h.cells.len(), h.way))
}

/// 入り口から地下へ下りる向き。点につながる階段か地下の通路から読む。
fn descent(elements_at: &[&ProcessedWay], node: &ProcessedNode) -> Option<(f64, f64)> {
    let under = |w: &ProcessedWay| {
        w.tags.get("tunnel").is_some_and(|v| v != "no")
            || w.tags.get("layer").is_some_and(|l| l.starts_with('-'))
            || w.tags.get("level").is_some_and(|l| l.contains('-'))
    };
    elements_at
        .iter()
        .filter(|w| is(&w.tags, "highway", "steps") || under(w))
        .min_by_key(|w| (!is(&w.tags, "highway", "steps"), w.id))
        .and_then(|w| {
            let i = w.nodes.iter().position(|n| n.id == node.id)?;
            let far = if i * 2 < w.nodes.len() {
                w.nodes.last()?
            } else {
                w.nodes.first()?
            };
            let d = (f64::from(far.x - node.x), f64::from(far.z - node.z));
            (d.0.hypot(d.1) >= 1.0).then_some(d)
        })
}

/// 駅名（「駅」を付ける）と出口の番号。
fn label(node: &ProcessedNode, stations: &[&ProcessedNode], scale: f64) -> Vec<String> {
    let station = stations
        .iter()
        .filter(|s| near(s, node, STATION_REACH_M * scale))
        .min_by_key(|s| {
            let (dx, dz) = (i64::from(s.x - node.x), i64::from(s.z - node.z));
            // 地下鉄の駅を、同じ場所のほかの鉄道の駅より先に選ぶ。
            let subway = is(&s.tags, "station", "subway") || is(&s.tags, "subway", "yes");
            (!subway, dx * dx + dz * dz, s.id)
        })
        .and_then(|s| s.tags.get("name"))
        .map(|n| {
            if n.ends_with('駅') {
                n.clone()
            } else {
                format!("{n}駅")
            }
        });
    let exit = node.tags.get("ref").map(|r| {
        if r.chars().all(|c| c.is_ascii_digit()) {
            format!("{r}番出口")
        } else {
            format!("{r}出口")
        }
    });
    station.into_iter().chain(exit).collect()
}

/// 上屋を置けるかどうかを調べるもの。
pub(crate) struct Surroundings<'a> {
    pub(crate) carriageway: &'a FnvHashSet<Xz>,
    /// 線路ぎわとホーム。
    pub(crate) keep_off: &'a dyn Fn(i32, i32) -> bool,
    /// 下に駅のホールやトンネルがある。
    pub(crate) hollow: &'a dyn Fn(i32, i32) -> bool,
}

/// 入り口ごとの上屋を決める。置けない入り口は飛ばし、元の建物をそのまま残す。
pub(crate) fn plan(
    elements: &[ProcessedElement],
    nodes: &[(&ProcessedNode, bool)],
    inputs: &StationInputs,
    around: &Surroundings,
) -> Vec<Kiosk> {
    let scale = inputs.scale;
    let huts = huts(elements, nodes, scale);
    let ids: FnvHashSet<u64> = nodes.iter().map(|(n, _)| n.id).collect();
    let mut paths: HashMap<u64, Vec<&ProcessedWay>> = HashMap::new();
    let mut stations: Vec<&ProcessedNode> = Vec::new();
    for element in elements {
        match element {
            ProcessedElement::Way(w) if w.tags.contains_key("highway") => {
                for n in w.nodes.iter().filter(|n| ids.contains(&n.id)) {
                    paths.entry(n.id).or_default().push(w);
                }
            }
            ProcessedElement::Node(n)
                if is(&n.tags, "railway", "station") && n.tags.contains_key("name") =>
            {
                stations.push(n)
            }
            _ => {}
        }
    }
    let mut out: Vec<Kiosk> = Vec::new();
    let mut taken: FnvHashSet<Xz> = FnvHashSet::default();
    for &(node, elevator) in nodes {
        let host = host(&huts, node);
        // 大きなビルの中の入り口は、ビルの一部なので何も建てない。
        if host.is_none() && inputs.building_footprints.contains(node.x, node.z) {
            continue;
        }
        let down = descent(paths.get(&node.id).map_or(&[], Vec::as_slice), node);
        let Some(mut kiosk) = place(node, elevator, host, down, inputs, around, &huts, &taken)
        else {
            continue;
        };
        kiosk.label = label(node, &stations, scale);
        taken.extend(kiosk.ground_cells());
        out.push(kiosk);
    }
    out
}

/// 屋根と同じ上屋を描いた、ほかの小さな建物（国土地理院の外形など）も合わせた敷地。
fn lot_of(host: &Hut, huts: &[Hut]) -> (FnvHashSet<Xz>, Vec<u64>) {
    let mut lot = host.cells.clone();
    let mut ways = vec![host.way];
    for h in huts.iter().filter(|h| h.way != host.way) {
        let shared = h.cells.iter().filter(|c| host.cells.contains(c)).count();
        if shared as f64 > SAME_LOT * h.cells.len() as f64 {
            lot.extend(h.cells.iter().copied());
            ways.push(h.way);
        }
    }
    (lot, ways)
}

/// 真ん中・向き・大きさの候補。
struct Shape {
    centre: (f64, f64),
    headings: Vec<Xz>,
    half: i32,
    len: i32,
}

/// 上屋の外形から。長い辺を奥行きにし、入り口の点がある端を正面にする。
fn shape_on_lot(node: &ProcessedNode, host: &Hut, down: Option<(f64, f64)>) -> Shape {
    let frame = Frame::of(host.cells.iter().copied());
    let span = |f: &dyn Fn(i32, i32) -> f64| {
        let (lo, hi) = host.cells.iter().fold((f64::MAX, f64::MIN), |(a, b), &c| {
            let v = f(c.0, c.1);
            (a.min(v), b.max(v))
        });
        (lo, hi, hi - lo + 1.0)
    };
    let (a0, a1, long) = span(&|x, z| frame.along(x, z));
    let (b0, b1, wide) = span(&|x, z| frame.across(x, z));
    let (am, bm) = ((a0 + a1) / 2.0, (b0 + b1) / 2.0);
    let centre = (
        frame.cx + am * frame.ux - bm * frame.uz,
        frame.cz + am * frame.uz + bm * frame.ux,
    );
    let inward = down.unwrap_or((centre.0 - f64::from(node.x), centre.1 - f64::from(node.z)));
    let e = if long < 1.3 * wide {
        axis_of(inward.0, inward.1)
    } else {
        let g = frame.grid_along();
        if inward.0 * f64::from(g.0) + inward.1 * f64::from(g.1) < 0.0 {
            (-g.0, -g.1)
        } else {
            g
        }
    };
    let mut headings = vec![e, (-e.0, -e.1)];
    if long < 1.3 * wide {
        headings.extend([right_of(e), (e.1, -e.0)]);
    }
    Shape {
        centre,
        headings,
        half: (((wide - 1.0) / 2.0).round() as i32).clamp(2, 4),
        len: (long.round() as i32).clamp(7, 18),
    }
}

/// 建物の外形が無い入り口。点を正面にして、階段の向きか、車道に沿った向きに置く。
fn shape_in_open(
    node: &ProcessedNode,
    down: Option<(f64, f64)>,
    carriageway: &FnvHashSet<Xz>,
    len: i32,
) -> Vec<Shape> {
    let road = (-12..=12)
        .flat_map(|dx: i32| (-12..=12).map(move |dz: i32| (dx, dz)))
        .filter(|&(dx, dz)| carriageway.contains(&(node.x + dx, node.z + dz)))
        .min_by_key(|&(dx, dz)| (dx * dx + dz * dz, dx, dz));
    let along = match (down, road) {
        (Some(d), _) => axis_of(d.0, d.1),
        (None, Some(r)) => right_of(axis_of(f64::from(r.0), f64::from(r.1))),
        (None, None) => (1, 0),
    };
    [
        along,
        (-along.0, -along.1),
        right_of(along),
        (along.1, -along.0),
    ]
    .into_iter()
    .map(|e| Shape {
        centre: (
            f64::from(node.x) + f64::from(e.0) * f64::from(len - 1) / 2.0,
            f64::from(node.z) + f64::from(e.1) * f64::from(len - 1) / 2.0,
        ),
        headings: vec![e],
        half: 2,
        len,
    })
    .collect()
}

#[allow(clippy::too_many_arguments)]
fn place(
    node: &ProcessedNode,
    elevator: bool,
    host: Option<&Hut>,
    down: Option<(f64, f64)>,
    inputs: &StationInputs,
    around: &Surroundings,
    huts: &[Hut],
    taken: &FnvHashSet<Xz>,
) -> Option<Kiosk> {
    let (lot, ways) = host.map(|h| lot_of(h, huts)).unwrap_or_default();
    let mut shapes = match host {
        Some(h) => vec![shape_on_lot(node, h, down)],
        None => shape_in_open(
            node,
            down,
            around.carriageway,
            if elevator { 5 } else { FREE_LEN },
        ),
    };
    if elevator {
        // 扉の向きは地図に無いので、前が一番開けている側へ向ける。
        for shape in &mut shapes {
            let Some(&e) = shape.headings.first() else {
                continue;
            };
            let q = right_of(e);
            shape.headings = vec![e, (-e.0, -e.1), q, (-q.0, -q.1)];
            shape.headings.sort_by_key(|&h| {
                let blocked = |j: &i32| {
                    let c = (
                        shape.centre.0.round() as i32 - h.0 * j,
                        shape.centre.1.round() as i32 - h.1 * j,
                    );
                    !lot.contains(&c) && inputs.building_footprints.contains(c.0, c.1)
                };
                let open = (1..=LIFT_VIEW).find(blocked).unwrap_or(LIFT_VIEW);
                std::cmp::Reverse(open)
            });
        }
    }
    let style = if elevator {
        Style::Elevator
    } else if host.is_some_and(|h| h.roof) {
        Style::Canopy
    } else {
        [Style::Stone, Style::Glass, Style::Canopy][(mix(node.id, 0x5b) % 3) as usize]
    };
    let mut nudges: Vec<Xz> = (-NUDGE..=NUDGE)
        .flat_map(|a| (-NUDGE..=NUDGE).map(move |b| (a, b)))
        .collect();
    nudges.sort_by_key(|&(a, b)| (a * a + b * b, a, b));
    for shape in &shapes {
        let sizes: Vec<(i32, i32)> = if elevator {
            vec![(2, shape.len.clamp(5, 7)), (2, 5)]
        } else {
            vec![
                (shape.half, shape.len),
                (2, shape.len),
                (2, shape.len.min(9)),
                (2, 7),
            ]
        };
        for (half, len) in sizes {
            for &e in &shape.headings {
                let back = f64::from(len - 1) / 2.0;
                let front = (
                    (shape.centre.0 - f64::from(e.0) * back).round() as i32,
                    (shape.centre.1 - f64::from(e.1) * back).round() as i32,
                );
                for &(a, b) in &nudges {
                    let front = (front.0 + a, front.1 + b);
                    let mut kiosk = Kiosk {
                        node: node.id,
                        style,
                        front,
                        e,
                        q: right_of(e),
                        half,
                        len,
                        street: ground_at(inputs.editor, front.0, front.1),
                        steps: 0,
                        linked: false,
                        lot: FnvHashSet::default(),
                        ways: Vec::new(),
                        label: Vec::new(),
                    };
                    if !stands(&kiosk, &lot, inputs, around, taken) {
                        continue;
                    }
                    if !elevator {
                        let over = kiosk.cells().any(|c| (around.hollow)(c.0, c.1));
                        kiosk.steps = (kiosk.len - 3)
                            .min(if over { STEPS_OVER_TUNNEL } else { STEPS })
                            .min(kiosk.street - lowest_floor() - 1)
                            .max(0);
                    }
                    kiosk.lot = lot;
                    kiosk.ways = ways;
                    return Some(kiosk);
                }
            }
        }
    }
    None
}

/// 上屋がその場所に建つか。車道・ほかの建物・線路・水の上は避け、正面の2マスは空ける。
fn stands(
    kiosk: &Kiosk,
    lot: &FnvHashSet<Xz>,
    inputs: &StationInputs,
    around: &Surroundings,
    taken: &FnvHashSet<Xz>,
) -> bool {
    let editor = inputs.editor;
    let clear = |c: Xz| {
        inputs.xzbbox.contains(&XZPoint::new(c.0, c.1))
            && (lot.contains(&c) || !inputs.building_footprints.contains(c.0, c.1))
            && !around.carriageway.contains(&c)
            && !(around.keep_off)(c.0, c.1)
            && !editor.is_lc_water(c.0, c.1)
            && !taken.contains(&c)
            && (ground_at(editor, c.0, c.1) - kiosk.street).abs() <= 2
    };
    let door = kiosk.half - 1;
    kiosk.cells().all(clear) && (1..=2).all(|j| (-door..=door).all(|l| clear(kiosk.at(-j, l))))
}

/// 型ごとの材料。4つの型の作りは image2mc-builder で実物の写真から起こしたもので、
/// `.claude/skills/image2mc-builder/scripts/subway_entrance.py` と同じ形・同じブロックにしてある。
struct Finish {
    wall: Block,
    roof: Block,
    floor: Block,
    light: Block,
}

fn finish(style: Style, ruined: bool) -> Finish {
    let (wall, roof) = match style {
        Style::Canopy => (QUARTZ_BRICKS, IRON_BLOCK),
        Style::Stone => (POLISHED_ANDESITE, POLISHED_ANDESITE),
        Style::Glass => (LIGHT_GRAY_CONCRETE, LIGHT_GRAY_CONCRETE),
        Style::Elevator => (POLISHED_ANDESITE, SMOOTH_STONE),
    };
    Finish {
        wall,
        roof,
        floor: POLISHED_ANDESITE,
        light: if ruined { roof } else { SEA_LANTERN },
    }
}

/// 上屋を建てる。`voids` に入れた空間は、地面を埋めたあとに空気へ戻る。
pub(crate) fn render(
    editor: &mut WorldEditor,
    kiosk: &Kiosk,
    voids: &mut Vec<StationVoid>,
    post_apocalyptic: bool,
) {
    let f = finish(kiosk.style, post_apocalyptic);
    clear_site(editor, kiosk, &f);
    if kiosk.steps > 0 {
        dig_stairs(editor, kiosk, voids, &f);
    }
    match kiosk.style {
        Style::Canopy => canopy(editor, kiosk, &f),
        Style::Stone => stone(editor, kiosk, &f),
        Style::Glass => glass(editor, kiosk, &f),
        Style::Elevator => elevator(editor, kiosk, &f),
    }
    // 駅が掘った口より上屋が長ければ、口の奥に手すりを付ける。
    if kiosk.linked && kiosk.len > 7 {
        for l in 1 - kiosk.half..kiosk.half {
            join(editor, kiosk, 5, l, 1, IRON_BARS);
        }
    }
    signs(editor, kiosk);
}

/// タイルの中のマスだけに置く。
fn set(editor: &mut WorldEditor, k: &Kiosk, j: i32, l: i32, up: i32, block: Block) {
    let (x, z) = k.at(j, l);
    if editor.in_bounds(x, z) {
        put(editor, block, x, k.street + up, z);
    }
}

fn set_with(
    editor: &mut WorldEditor,
    k: &Kiosk,
    j: i32,
    l: i32,
    up: i32,
    block: BlockWithProperties,
) {
    let (x, z) = k.at(j, l);
    if editor.in_bounds(x, z) {
        put_with(editor, block, x, k.street + up, z);
    }
}

/// となりとつながる手すりやガラス。
fn join(editor: &mut WorldEditor, k: &Kiosk, j: i32, l: i32, up: i32, block: Block) {
    let (x, z) = k.at(j, l);
    if editor.in_bounds(x, z) {
        put(editor, AIR, x, k.street + up, z);
        place_connected(editor, block, x, k.street + up, z);
    }
}

/// 上を空け、床と正面の点字ブロックを敷く。
fn clear_site(editor: &mut WorldEditor, k: &Kiosk, f: &Finish) {
    for j in -1..k.len {
        for l in -k.half..=k.half {
            for up in 1..=BAND + 4 {
                set(editor, k, j, l, up, AIR);
            }
            // 駅が掘った階段の口（奥へ5マス）は残す。
            if j < 0 || !k.linked || j > 5 {
                set(editor, k, j, l, 0, f.floor);
            }
        }
    }
    let mut paving = -1;
    if k.style == Style::Canopy {
        // 歩道から半マス上がる踏み台。点字ブロックはその手前。
        for l in -k.half..=k.half {
            set_with(editor, k, -1, l, 1, slab(SMOOTH_QUARTZ_SLAB, "bottom"));
        }
        paving = -2;
    }
    for l in 1 - k.half..k.half {
        let (x, z) = k.at(paving, l);
        // 踏み台の手前は歩道なので、高さが違う所には敷かない。
        if paving == -1 || ground_at(editor, x, z) == k.street {
            set_with(editor, k, paving, l, 0, slab(BAMBOO_SLAB, "double"));
        }
    }
}

/// 踊り場までの階段。突き当たりは閉じた扉。
fn dig_stairs(editor: &mut WorldEditor, k: &Kiosk, voids: &mut Vec<StationVoid>, f: &Finish) {
    let up_the_stairs = facing_of((-k.e.0, -k.e.1));
    let bottom = -k.steps - 1;
    for j in 0..k.len {
        for l in -k.half..=k.half {
            let (x, z) = k.at(j, l);
            if !editor.in_bounds(x, z) {
                continue;
            }
            if l.abs() == k.half || j == k.len - 1 {
                for up in bottom..=0 {
                    put(editor, f.wall, x, k.street + up, z);
                }
                continue;
            }
            let step = -j.min(k.steps + 1);
            for up in bottom..step {
                put(editor, f.floor, x, k.street + up, z);
            }
            if j <= k.steps {
                put_with(
                    editor,
                    stairs(POLISHED_ANDESITE_STAIRS, up_the_stairs, false),
                    x,
                    k.street + step,
                    z,
                );
            } else {
                put(editor, f.floor, x, k.street + step, z);
            }
            void(editor, voids, x, z, k.street + step + 1, k.street);
        }
    }
    if k.steps >= 3 {
        for half in [("lower", 1), ("upper", 2)] {
            let door = with_props(
                IRON_DOOR,
                &[("facing", facing_name((-k.e.0, -k.e.1))), ("half", half.0)],
            );
            set_with(editor, k, k.len - 1, 0, bottom + half.1, door);
        }
        set(editor, k, k.len - 1, 0, bottom + 3, f.light);
    }
}

/// 屋根を1枚。`ahead` は正面へ出す軒、`side` は左右へ出す軒。
fn roof(editor: &mut WorldEditor, k: &Kiosk, block: Block, ahead: i32, side: i32) {
    for j in -ahead..k.len {
        for l in -k.half - side..=k.half + side {
            let (x, z) = k.at(j, l);
            // 軒がとなりの建物に食い込まないようにする。
            let up = k.street + BAND + 1;
            if editor.in_bounds(x, z)
                && (l.abs() <= k.half
                    || editor.get_block_absolute(x, up, z).is_none_or(|b| b == AIR))
            {
                put(editor, block, x, up, z);
            }
        }
    }
}

/// 看板の帯。左の端は標識を付ける色、残りは板の色。
fn band(editor: &mut WorldEditor, k: &Kiosk, j: i32, up: i32, reach: i32, board: Block) {
    for l in -reach..=reach {
        let block = if l == -reach { GREEN_CONCRETE } else { board };
        set(editor, k, j, l, up, block);
    }
}

/// 明るい金属の厚い屋根が張り出し、細い柱で受ける（大阪メトロ なかもず駅1番）。
fn canopy(editor: &mut WorldEditor, k: &Kiosk, f: &Finish) {
    let last = k.len - 1;
    let posts = [1, last / 2 + 1, last];
    for l in [-k.half, k.half] {
        // 白いタイルの低い塀。前の端だけ赤いレンガ。
        for j in 0..=last {
            set(editor, k, j, l, 1, if j == 0 { BRICK } else { f.wall });
        }
        for j in posts {
            for up in 2..=BAND {
                join(editor, k, j, l, up, ANDESITE_WALL);
            }
        }
        for j in (1..last).filter(|j| !posts.contains(j)) {
            join(editor, k, j, l, 2, IRON_BARS);
        }
    }
    // 奥の壁いっぱいの縦格子。黒い板の1マス手前に格子を立てる。
    for l in 1 - k.half..k.half {
        set(editor, k, last, l, 1, SMOOTH_STONE);
        for up in 2..=BAND {
            set(editor, k, last, l, up, BLACK_CONCRETE);
            join(editor, k, last - 1, l, up, IRON_BARS);
        }
    }
    roof(editor, k, f.roof, 1, 1);
    // 軒の裏の横長の明かり。
    for j in (0..last).step_by(4) {
        for l in 1 - k.half..k.half {
            set(editor, k, j, l, BAND + 1, f.light);
        }
    }
    band(editor, k, 1, BAND, k.half - 1, WHITE_CONCRETE);
    // 屋根の上の標識。
    for up in [BAND + 2, BAND + 3] {
        join(editor, k, 1, 0, up, ANDESITE_WALL);
    }
    set(editor, k, 1, 0, BAND + 4, GREEN_CONCRETE);
}

/// 石のタイルの箱の正面に、光る大きな看板の箱が載る（東京メトロ 茅場町駅）。
fn stone(editor: &mut WorldEditor, k: &Kiosk, f: &Finish) {
    let last = k.len - 1;
    for j in 0..k.len {
        for l in -k.half..=k.half {
            let side = l.abs() == k.half;
            if !side && j != last {
                continue;
            }
            for up in 1..=BAND {
                if side && up == BAND - 1 && (2..=4).contains(&j) {
                    join(editor, k, j, l, up, GLASS_PANE);
                } else {
                    set(editor, k, j, l, up, f.wall);
                }
            }
        }
    }
    // 開口の上の黒い羽根板。
    for l in 1 - k.half..k.half {
        set(editor, k, 1, l, BAND, BLACK_CONCRETE);
        join(editor, k, 0, l, BAND, NETHER_BRICK_FENCE);
    }
    roof(editor, k, f.roof, 0, 0);
    for j in (2..last).step_by(2) {
        set(editor, k, j, 0, BAND + 1, f.light);
    }
    for l in -k.half..=k.half {
        set(editor, k, -1, l, BAND, GLASS); // ガラスのひさし
        for up in [BAND + 1, BAND + 2] {
            set(editor, k, 0, l, up, WHITE_CONCRETE);
        }
        set(editor, k, 1, l, BAND + 2, WHITE_CONCRETE);
    }
    // 看板の箱の左の面は標識の色。標識は左上に付ける。
    for (j, up) in [(0, BAND + 1), (1, BAND + 2)] {
        set(editor, k, j, -k.half, up, GREEN_CONCRETE);
    }
    set(editor, k, 0, -k.half, BAND + 2, GREEN_CONCRETE);
}

/// 前へ倒れた金属の枠に、斜めの桟が入ったガラス張り（東京メトロ 日本橋駅A13）。
fn glass(editor: &mut WorldEditor, k: &Kiosk, f: &Finish) {
    let last = k.len - 1;
    // 斜めの桟（奥へのマス、高さ）。足元が前、頭が奥。
    let braces = [(1, 2), (2, 3), (3, 4), (last - 1, 4)];
    for j in 0..k.len {
        for l in -k.half..=k.half {
            let side = l.abs() == k.half;
            if !side && j != last {
                continue;
            }
            for up in 1..=BAND {
                let frame = side && (j == 0 || j == last || braces.contains(&(j, up)));
                if frame || up == 1 {
                    set(editor, k, j, l, up, f.wall);
                }
            }
        }
    }
    // 枠を置き終えてから、すき間にガラスをつなぐ。
    for j in 0..k.len {
        for l in -k.half..=k.half {
            let side = l.abs() == k.half;
            if !side && j != last {
                continue;
            }
            for up in 2..=BAND {
                let frame = side && (j == 0 || j == last || braces.contains(&(j, up)));
                if !frame {
                    join(editor, k, j, l, up, GLASS_PANE);
                }
            }
        }
    }
    // 屋根は正面が高く、奥は半マス下がる。
    roof(editor, k, f.roof, 1, 0);
    for j in 4..k.len {
        for l in -k.half..=k.half {
            let low = slab(POLISHED_ANDESITE_SLAB, "bottom");
            set_with(editor, k, j, l, BAND + 1, low);
        }
    }
    // 正面の枠は上へ行くほど前へ傾く。
    for l in [-k.half, k.half] {
        let brace = stairs(POLISHED_ANDESITE_STAIRS, facing_of(k.e), true);
        set_with(editor, k, -1, l, BAND, brace);
    }
    set(editor, k, 2, 0, BAND + 1, f.light);
    band(editor, k, 0, BAND, k.half - 1, WHITE_CONCRETE);
    // 屋根の横の四角い標識。
    set(editor, k, 3, k.half, BAND + 2, GREEN_CONCRETE);
}

/// 角を落とした金属の塔。上は明るい幕板、下は少し暗い板（大阪メトロ なかもず駅のエレベーター）。
fn elevator(editor: &mut WorldEditor, k: &Kiosk, f: &Finish) {
    let last = k.len - 1;
    for j in 0..k.len {
        for l in -k.half..=k.half {
            let (side, end) = (l.abs() == k.half, j == 0 || j == last);
            if side && end {
                continue; // 角を落とす
            }
            if side || end {
                for up in 1..BAND {
                    let window = up >= 2 && side && (2..=last - 2).contains(&j);
                    let block = if window { GRAY_STAINED_GLASS } else { f.wall };
                    set(editor, k, j, l, up, block);
                }
            }
            for up in [BAND, BAND + 1] {
                set(editor, k, j, l, up, f.roof);
            }
        }
    }
    set(editor, k, last / 2, 0, BAND, f.light);
    // 扉はマスの奥側に付ける。手前側だと、落とした角から扉の裏へ回り込める。
    for (half, up) in [("lower", 1), ("upper", 2)] {
        for (l, hinge) in [(-1, "right"), (0, "left")] {
            let door = with_props(
                IRON_DOOR,
                &[
                    ("facing", facing_name((-k.e.0, -k.e.1))),
                    ("half", half),
                    ("hinge", hinge),
                ],
            );
            set_with(editor, k, 0, l, up, door);
        }
    }
    // 呼びボタン。押すと、となりの扉が開く。
    let button = with_props(
        STONE_BUTTON,
        &[
            ("face", "wall"),
            ("facing", facing_name((-k.e.0, -k.e.1))),
            ("powered", "false"),
        ],
    );
    set_with(editor, k, -1, 1, 2, button);
    band(editor, k, 0, 3, 1, BLACK_CONCRETE);
}

/// 架空の Arnis の標識と、駅名・出口の番号。看板は会社ごとに違い、OSM だけでは合わせられないので、
/// 本物の看板は写真から作る image2mc-builder で付ける。
///看板を持たない書き出し形式では何もしない。
fn signs(editor: &mut WorldEditor, k: &Kiosk) {
    let Some(ctx) = editor.signage() else {
        return;
    };
    let logo = DecalKey::Pictogram(ctx.region.metro_logo());
    let front = facing_of((-k.e.0, -k.e.1));
    let all = [2i8, 3, 4, 5];
    // 帯のある列、帯の高さ、文字の高さ（ブロック）、帯の半分の幅。
    let (j, up, high, reach) = match k.style {
        Style::Canopy => (1, BAND, 1.0, k.half - 1),
        Style::Stone => (0, BAND + 1, 2.0, k.half),
        Style::Glass => (0, BAND, 1.0, k.half - 1),
        Style::Elevator => (0, 3, 1.0, 1),
    };
    let mut logos: Vec<(i32, i32, i32, &[i8])> =
        vec![(j, -reach, up, std::slice::from_ref(&front))];
    match k.style {
        Style::Canopy => logos.push((1, 0, BAND + 4, &all)),
        Style::Glass => logos.push((3, k.half, BAND + 2, &all)),
        Style::Stone => logos[0].2 = BAND + 2,
        Style::Elevator => {}
    }
    for (j, l, up, faces) in logos {
        let (x, z) = k.at(j, l);
        if editor.owns(x, z) && editor.in_bounds(x, z) {
            for &facing in faces {
                editor.place_decal_panel(x, k.street + up, z, facing, &logo, true, false);
            }
        }
    }
    let (x, z) = k.at(j, 0);
    if editor.owns(x, z) && editor.in_bounds(x, z) {
        ctx.note("subway kiosks", x, k.street + 1, z);
        lettering(editor, k, j, up, high, reach);
    }
}

/// 帯の白い所に、駅名と出口の番号を1行で書く。収録フォントに漢字が無いので、ゲームの文字表示を使う。
fn lettering(editor: &mut WorldEditor, k: &Kiosk, j: i32, up: i32, high: f64, reach: i32) {
    // 駅名も出口の番号も地図に無ければ、架空の路線の名前にする。
    let text = if k.label.is_empty() {
        "ARNIS SUBWAY".to_string()
    } else {
        k.label.join(" ")
    };
    // ゲームの文字は、倍率1で全角9・半角6・行の高さ10。40で1ブロック。
    let units: i32 = text.chars().map(|c| if c.is_ascii() { 6 } else { 9 }).sum();
    let width = f64::from(2 * reach) - 0.2;
    let scale = (width * 40.0 / f64::from(units)).min(high * 0.8 * 40.0 / 10.0);
    // 白い所の真ん中。左端の1マスは路線の色。帯の面から少し浮かせる。
    let (cx, cz) = k.at(j, 0);
    let out = 0.52;
    let x = f64::from(cx) + 0.5 + 0.5 * f64::from(k.q.0) - out * f64::from(k.e.0);
    let z = f64::from(cz) + 0.5 + 0.5 * f64::from(k.q.1) - out * f64::from(k.e.1);
    let y = f64::from(k.street + up) + (high - scale * 10.0 / 40.0) / 2.0;
    let yaw = match facing_of((-k.e.0, -k.e.1)) {
        2 => 180.0,
        3 => 0.0,
        4 => 90.0,
        _ => 270.0,
    };
    let floats = |v: &[f32]| Value::List(v.iter().map(|&f| Value::Float(f)).collect());
    let s = scale as f32;
    let transformation = HashMap::from([
        ("translation".to_string(), floats(&[0.0, 0.0, 0.0])),
        ("left_rotation".to_string(), floats(&[0.0, 0.0, 0.0, 1.0])),
        ("scale".to_string(), floats(&[s, s, s])),
        ("right_rotation".to_string(), floats(&[0.0, 0.0, 0.0, 1.0])),
    ]);
    // エレベーターの帯だけは黒地。
    let color = if k.style == Style::Elevator {
        "white"
    } else {
        "black"
    };
    let json = serde_json::json!({ "text": text, "color": color }).to_string();
    let extra = HashMap::from([
        ("text".to_string(), Value::String(json)),
        ("billboard".to_string(), Value::String("fixed".to_string())),
        ("background".to_string(), Value::Int(0)),
        ("line_width".to_string(), Value::Int(1000)),
        ("Rotation".to_string(), floats(&[yaw, 0.0])),
        (
            "transformation".to_string(),
            Value::Compound(transformation),
        ),
    ]);
    editor.add_entity_exact("minecraft:text_display", x, y, z, k.node as i64, extra);
}

/// 建てた上屋の控えを、ワールドの subway_entrances.json に書く。image2mc-builder が、写真に合わせて
/// 作り直すときに位置と向きを読む。1つも無ければ書かない。
pub(crate) fn save(kiosks: &[Kiosk], world: &Path) -> std::io::Result<()> {
    if kiosks.is_empty() {
        return Ok(());
    }
    let list: Vec<serde_json::Value> = kiosks
        .iter()
        .map(|k| {
            serde_json::json!({
                "osm_node": k.node,
                "style": match k.style {
                    Style::Canopy => "canopy",
                    Style::Stone => "stone",
                    Style::Glass => "glass",
                    Style::Elevator => "elevator",
                },
                "front": [k.front.0, k.front.1],
                "inward": [k.e.0, k.e.1],
                "half_width": k.half,
                "length": k.len,
                "ground": k.street,
                "steps": k.steps,
                "linked_to_platform": k.linked,
                "label": k.label,
                "replaced_buildings": k.ways,
            })
        })
        .collect();
    let json = serde_json::to_string_pretty(&list)?;
    std::fs::write(world.join("subway_entrances.json"), json)?;
    println!(
        "Saved {} subway entrances to {}",
        kiosks.len(),
        world.join("subway_entrances.json").display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::stations::StationIndex;
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;
    use crate::coordinate_system::geographic::LLBBox;
    use crate::element_processing::bridge_styles::BridgeOutlineIndex;
    use crate::element_processing::bridges::BridgeStructureMap;
    use crate::element_processing::highways::HighwayConnectivityMap;
    use crate::element_processing::rail_track::RailJoins;
    use crate::floodfill_cache::CoordinateBitmap;
    use std::collections::HashSet;
    use std::path::PathBuf;

    const ENTRANCE: &[(&str, &str)] = &[("railway", "subway_entrance"), ("ref", "1")];

    fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn node(id: u64, x: i32, z: i32, t: &[(&str, &str)]) -> ProcessedElement {
        ProcessedElement::Node(ProcessedNode {
            id,
            tags: tags(t).into(),
            x,
            z,
        })
    }

    fn way(id: u64, pts: &[Xz], t: &[(&str, &str)]) -> ProcessedElement {
        let nodes = pts
            .iter()
            .enumerate()
            .map(|(i, &(x, z))| ProcessedNode {
                id: id * 100 + i as u64,
                tags: Default::default(),
                x,
                z,
            })
            .collect();
        ProcessedElement::Way(ProcessedWay {
            id,
            nodes,
            tags: tags(t),
        })
    }

    fn rect(x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Xz> {
        vec![(x0, z0), (x1, z0), (x1, z1), (x0, z1), (x0, z0)]
    }

    fn editor_on(xzbbox: &XZBBox) -> WorldEditor<'_> {
        let llbbox = LLBBox::new(34.55, 135.50, 34.56, 135.51).unwrap();
        WorldEditor::new(PathBuf::from("/dev/null/unused"), xzbbox, llbbox)
    }

    /// 平らな地面の街。`buildings` は建物の外形、`roads` は車道の四角。
    struct Town {
        xzbbox: XZBBox,
        elements: Vec<ProcessedElement>,
        buildings: Vec<(i32, i32, i32, i32)>,
        roads: Vec<(i32, i32, i32, i32)>,
    }

    impl Town {
        fn new(elements: Vec<ProcessedElement>) -> Self {
            Self {
                xzbbox: XZBBox::rect_from_min_max(0, 0, 200, 200).unwrap(),
                elements,
                buildings: Vec::new(),
                roads: Vec::new(),
            }
        }

        fn with_inputs<T>(&self, kiosks: bool, run: impl FnOnce(&StationInputs) -> T) -> T {
            let editor = editor_on(&self.xzbbox);
            let outlines = BridgeOutlineIndex::build(&[]);
            let bridges = BridgeStructureMap::build(
                &[],
                &editor,
                &HighwayConnectivityMap::new(),
                &outlines,
                1.0,
            );
            let none = CoordinateBitmap::new(&self.xzbbox);
            let mut footprints = CoordinateBitmap::new(&self.xzbbox);
            for &(x0, z0, x1, z1) in &self.buildings {
                for x in x0..=x1 {
                    for z in z0..=z1 {
                        footprints.set(x, z);
                    }
                }
            }
            run(&StationInputs {
                editor: &editor,
                xzbbox: &self.xzbbox,
                bridges: &bridges,
                tunnel_footprint: &none,
                building_footprints: &footprints,
                road_mask: &none,
                rail_joins: &RailJoins::default(),
                scale: 1.0,
                timeout: None,
                underground: true,
                roofs: true,
                skips: &HashSet::new(),
                kiosks,
            })
        }

        fn carriageway(&self) -> FnvHashSet<Xz> {
            self.roads
                .iter()
                .flat_map(|&(x0, z0, x1, z1)| {
                    (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z)))
                })
                .collect()
        }

        fn plan(&self) -> Vec<Kiosk> {
            let road = self.carriageway();
            self.with_inputs(true, |inputs| {
                plan(
                    &self.elements,
                    &entrance_nodes(&self.elements, 1.0),
                    inputs,
                    &Surroundings {
                        carriageway: &road,
                        keep_off: &|_, _| false,
                        hollow: &|_, _| false,
                    },
                )
            })
        }

        fn index(&self, kiosks: bool) -> StationIndex {
            self.with_inputs(kiosks, |inputs| StationIndex::build(&self.elements, inputs))
        }
    }

    /// なかもず駅1番のように、屋根の南の端に入り口の点がある街。
    fn roofed() -> Town {
        let mut town = Town::new(vec![
            way(7, &rect(100, 100, 104, 111), &[("building", "roof")]),
            node(1, 102, 111, ENTRANCE),
            node(2, 120, 120, &[("railway", "station"), ("name", "なかもず")]),
        ]);
        town.buildings.push((100, 100, 104, 111));
        town
    }

    #[test]
    fn a_small_roof_becomes_a_canopy_open_at_the_entrance_end() {
        let kiosks = roofed().plan();
        assert_eq!(kiosks.len(), 1);
        let k = &kiosks[0];
        assert_eq!(k.style, Style::Canopy);
        assert_eq!(k.e, (0, -1), "入り口の点は南の端なので、北へ下りる");
        assert_eq!((k.half, k.len), (2, 12));
        assert_eq!(k.ways, vec![7]);
        assert_eq!(k.label, vec!["なかもず駅", "1番出口"]);
        assert_eq!(k.steps, STEPS);
    }

    #[test]
    fn the_same_hut_from_another_source_is_replaced_too() {
        let mut town = roofed();
        town.elements.push(way(
            8,
            &rect(101, 101, 105, 111),
            &[("building", "yes"), ("source", "GSI")],
        ));
        town.buildings.push((101, 101, 105, 111));
        let mut ways = town.plan()[0].ways.clone();
        ways.sort_unstable();
        assert_eq!(ways, vec![7, 8]);
    }

    #[test]
    fn an_entrance_inside_a_large_building_is_left_alone() {
        let mut town = Town::new(vec![
            way(7, &rect(80, 80, 120, 120), &[("building", "office")]),
            node(1, 100, 100, ENTRANCE),
        ]);
        town.buildings.push((80, 80, 120, 120));
        assert!(town.plan().is_empty());
    }

    #[test]
    fn a_kiosk_without_an_outline_keeps_off_the_road_and_the_buildings() {
        let mut town = Town::new(vec![node(1, 100, 106, ENTRANCE)]);
        town.roads.push((0, 110, 200, 125));
        town.buildings.push((0, 80, 200, 101));
        let kiosks = town.plan();
        let road = town.carriageway();
        assert_eq!(kiosks.len(), 1);
        let k = &kiosks[0];
        assert_eq!(k.e.1, 0, "車道に沿って置く");
        for c in k.cells() {
            assert!(!road.contains(&c), "{c:?} は車道の上");
            assert!(c.1 > 101, "{c:?} は建物の中");
        }
    }

    #[test]
    fn a_pavement_too_narrow_for_a_kiosk_gets_none() {
        let mut town = Town::new(vec![node(1, 100, 103, ENTRANCE)]);
        town.roads.push((0, 105, 200, 125));
        town.buildings.push((0, 80, 200, 101));
        assert!(town.plan().is_empty());
    }

    #[test]
    fn only_lifts_beside_a_subway_entrance_get_a_tower() {
        let lift = |id, x, t: &[(&str, &str)]| {
            let mut all = vec![("highway", "elevator")];
            all.extend_from_slice(t);
            node(id, x, 100, &all)
        };
        let town = Town::new(vec![
            node(1, 20, 100, ENTRANCE),
            lift(2, 50, &[]),
            lift(3, 65, &[("level", "0;1")]),
            lift(4, 190, &[]),
        ]);
        let mut lifts: Vec<u64> = town
            .plan()
            .iter()
            .filter(|k| k.style == Style::Elevator)
            .map(|k| k.node)
            .collect();
        lifts.sort_unstable();
        assert_eq!(lifts, vec![2]);
    }

    #[test]
    fn a_lift_opens_towards_the_clear_side() {
        let mut town = Town::new(vec![
            node(1, 60, 100, ENTRANCE),
            way(7, &rect(98, 98, 102, 102), &[("building", "yes")]),
            node(2, 100, 98, &[("highway", "elevator")]),
        ]);
        town.buildings.push((98, 98, 102, 102));
        town.buildings.push((80, 80, 120, 93));
        town.buildings.push((80, 80, 94, 120));
        town.buildings.push((80, 107, 120, 120));
        let kiosks = town.plan();
        let lift = kiosks.iter().find(|k| k.node == 2).unwrap();
        assert_eq!(lift.e, (-1, 0), "東だけが開けている");
    }

    #[test]
    fn a_kiosk_over_reachable_platforms_opens_onto_their_stairs() {
        let mut town = roofed();
        town.elements.push(way(
            1000,
            &[(10, 60), (190, 60)],
            &[("railway", "subway"), ("tunnel", "yes")],
        ));
        town.elements.push(way(
            1001,
            &rect(70, 62, 140, 67),
            &[("railway", "platform"), ("location", "underground")],
        ));
        let index = town.index(true);
        let k = index.kiosk(1).unwrap();
        assert!(k.linked, "ホームまで階段がつながる");
        assert_eq!(k.steps, 0, "自分では掘らない");
        let mut editor = editor_on(&town.xzbbox);
        let mut voids = Vec::new();
        index.render(&mut editor, &mut voids, false);
        super::super::stations::carve_voids(&mut editor, &voids);
        for j in 0..5 {
            for up in 1..=3 {
                let (x, z) = k.at(j, 0);
                assert!(
                    editor
                        .get_block_absolute(x, k.street + up, z)
                        .is_none_or(|b| b == AIR),
                    "正面から {j} マス目がふさがっている"
                );
            }
        }
    }

    #[test]
    fn the_index_takes_over_the_hut_only_when_asked() {
        let town = roofed();
        let on = town.index(true);
        assert!(on.draws_building(7) && on.shelters(1));
        let off = town.index(false);
        assert!(!off.draws_building(7) && !off.shelters(1));
    }

    #[test]
    fn every_style_leaves_a_way_in_and_walkable_stairs() {
        let xzbbox = XZBBox::rect_from_min_max(0, 0, 60, 60).unwrap();
        for style in [Style::Canopy, Style::Stone, Style::Glass] {
            for (half, len) in [(2, 7), (2, 9), (3, 12), (4, 18)] {
                for e in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                    let k = Kiosk {
                        node: 1,
                        style,
                        front: (30, 30),
                        e,
                        q: right_of(e),
                        half,
                        len,
                        street: 0,
                        steps: STEPS.min(len - 3),
                        linked: false,
                        lot: FnvHashSet::default(),
                        ways: Vec::new(),
                        label: Vec::new(),
                    };
                    let mut editor = editor_on(&xzbbox);
                    let mut voids = Vec::new();
                    render(&mut editor, &k, &mut voids, false);
                    super::super::stations::carve_voids(&mut editor, &voids);
                    let open = |j: i32, up: i32| {
                        let (x, z) = k.at(j, 0);
                        editor.get_block_absolute(x, up, z).is_none_or(|b| b == AIR)
                    };
                    for j in -1..len - 1 {
                        // 踏み台のある型は、手前の1マスが半マス上がる。
                        let raised = i32::from(j < 0 && style == Style::Canopy);
                        let step = raised - j.clamp(0, k.steps + 1);
                        assert!(!open(j, step), "{style:?} {half}x{len} 段 {j} が無い");
                        for up in step + 1..=step + 3 {
                            assert!(open(j, up), "{style:?} {half}x{len} 段 {j} の頭がつかえる");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_japanese_mark_is_a_bundled_fictional_one() {
        let mark = crate::decals::region::SignRegion::Japan.metro_logo();
        assert_eq!(mark, "arnis_subway");
        assert!(crate::decals::pictograms::asset(mark).is_some());
    }

    #[test]
    fn the_record_lists_what_was_built() {
        let dir = tempfile::tempdir().unwrap();
        save(&[], dir.path()).unwrap();
        assert!(!dir.path().join("subway_entrances.json").exists());
        save(&roofed().plan(), dir.path()).unwrap();
        let text = std::fs::read_to_string(dir.path().join("subway_entrances.json")).unwrap();
        let list: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(list[0]["style"], "canopy");
        assert_eq!(list[0]["inward"], serde_json::json!([0, -1]));
        assert_eq!(list[0]["replaced_buildings"], serde_json::json!([7]));
    }
}
