//! arnis-jp: 日本の地下鉄の入り口（歩道にある小さな上屋と、エレベーターの塔）を建てる。
//!
//! 入り口は OSM の点 `railway=subway_entrance` と `highway=elevator` で分かる。日本ではその点の上に、
//! 上屋の外形が小さな建物（`building=roof` / `yes`、10〜100 m² ほど）として描かれていることが多い。
//! そのまま建てると窓と木の扉が付いた普通の家になるので、建物の代わりに入り口の型を置く。
//!
//! 1. [`plan`] が、点と小さな建物から [`Kiosk`]（位置・向き・大きさ・型）を決める
//! 2. 駅の処理（stations.rs）が、地下のホームまで階段をつなげられるかを試す。つながれば階段はそちらが掘る
//! 3. [`render`] が、地上の上屋を建てる。つながらなかった入り口は、途中の踊り場までの階段も掘る

mod build;

pub(crate) use build::render;

use crate::coordinate_system::cartesian::XZPoint;
use crate::element_processing::stations::{
    bbox_of, ground_at, ring_cells, Frame, StationInputs, Xz,
};
use crate::element_processing::structure_kit::{axis_of, mix};
use crate::element_processing::tunnel_grade::lowest_floor;
use crate::osm_parser::{ProcessedElement, ProcessedNode, ProcessedWay};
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

/// 地図の中の、地下鉄の入り口とエレベーター。`bridge_lifts` は歩道橋へ上がるエレベーターの点で、
/// 水流エレベーター（water_lift.rs）が建つので除く。
pub(crate) fn entrance_nodes<'e>(
    elements: &'e [ProcessedElement],
    scale: f64,
    bridge_lifts: &FnvHashSet<u64>,
) -> Vec<(&'e ProcessedNode, bool)> {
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
                || (!bridge_lifts.contains(&n.id)
                    && !above_ground_only(&n.tags)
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
mod tests;
