//! arnis-jp: コマンドで動くエレベーターの、かご・扉・ボタン。
//!
//! 形は小さくしたバニラのブロック（`block_display`）で、リソースパックは要らない。
//! 動かすのはデータパックの `lift_jp`。上りは人に浮遊の効果をかけ、下りは見えないハッピーガストの背中に
//! 立たせる。背中に立つ仕組みは、動画「きっとみんなが求めている統合版のエレベーター」
//! （<https://www.youtube.com/watch?v=1wZAhf2jYm0>）を手本にした。ハッピーガストがいるのは Minecraft 1.21.6 から。
//!
//! 階の数と高さは [`LiftCar::floors`] で決まる。かごの通り道と扉の口（縦穴）のブロックは、呼ぶ側が置く。
//! 縦穴は幅4・奥行き3で、`light` で埋める。着いた階の床は、データパックが `light` をバリアに替えて作る。

use crate::element_processing::stations::Xz;
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use std::collections::HashMap;

/// 根元のエンティティから、かごの床まで。ハッピーガストの背中が床の高さになる。
/// データパックの `lift_jp` にも同じ数がある。
const SEAT: f64 = 4.51;
/// かごの内側の、扉の横にある操作盤の位置と、ボタンの段の間隔。
const PANEL: f64 = 1.47;
const PANEL_PITCH: f64 = 0.3;
/// 階の表示の色。
const SIGN_COLOR: &str = "#ffb040";

const IRON: &str = "iron_block";
const WHITE: &str = "white_concrete";
const BLACK: &str = "black_concrete";
const RAIL: &str = "gray_concrete";

type Nbt = HashMap<String, Value>;
/// 箱の範囲（始まり, 終わり）。
type Span = (f64, f64);

/// エレベーター1基。(a, c) は、扉から外を見て左へ a、外へ c。
pub(crate) struct LiftCar {
    /// 街の中で何番目か。1から。
    pub(crate) number: i32,
    /// かごの真ん中。
    pub(crate) centre: (f64, f64),
    /// 扉から外への向き。
    pub(crate) out: Xz,
    /// 各階の、足が乗る高さ。下から。
    pub(crate) floors: Vec<i32>,
}

fn floats(v: &[f64]) -> Value {
    Value::List(v.iter().map(|&f| Value::Float(f as f32)).collect())
}

fn compound<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Compound(pairs.map(|(k, v)| (k.to_string(), v)).into())
}

fn put(nbt: &mut Nbt, key: &str, value: Value) {
    nbt.insert(key.to_string(), value);
}

fn transformation(translation: [f64; 3], scale: [f64; 3]) -> Value {
    compound([
        ("translation", floats(&translation)),
        ("scale", floats(&scale)),
        ("left_rotation", floats(&[0.0, 0.0, 0.0, 1.0])),
        ("right_rotation", floats(&[0.0, 0.0, 0.0, 1.0])),
    ])
}

impl LiftCar {
    fn yaw(&self) -> f64 {
        match self.out {
            (0, 1) => 0.0,
            (-1, 0) => 90.0,
            (0, -1) => -180.0,
            _ => -90.0,
        }
    }

    fn at(&self, a: f64, c: f64) -> (f64, f64) {
        let (ox, oz) = (f64::from(self.out.0), f64::from(self.out.1));
        (
            self.centre.0 + oz * a + ox * c,
            self.centre.1 - ox * a + oz * c,
        )
    }

    /// どの部品にも付くもの。`data` はデータパックが最初に見たときに読む。
    fn part(&self, tags: &[&str], turn: f64, data: &[(&str, Value)]) -> Nbt {
        let tags = ["arnis.lift_part", "arnis.lift_new"]
            .iter()
            .chain(tags)
            .map(|t| Value::String(t.to_string()))
            .collect();
        let mut about: Nbt = data
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        put(&mut about, "lift", Value::Int(self.number));
        Nbt::from([
            ("Tags".to_string(), Value::List(tags)),
            ("Rotation".to_string(), floats(&[self.yaw() + turn, 0.0])),
            ("data".to_string(), Value::Compound(about)),
        ])
    }

    /// 小さくしたブロック1つ。`light` は明るさ。
    fn slab(
        &self,
        (a, y, c): (Span, Span, Span),
        block: &str,
        light: i32,
        tags: &[&str],
        data: &[(&str, Value)],
    ) -> Nbt {
        let mut nbt = self.part(tags, 0.0, data);
        put(
            &mut nbt,
            "id",
            Value::String("minecraft:block_display".into()),
        );
        put(
            &mut nbt,
            "block_state",
            compound([("Name", Value::String(format!("minecraft:{block}")))]),
        );
        put(&mut nbt, "brightness", brightness(light));
        put(
            &mut nbt,
            "transformation",
            transformation([a.0, y.0, c.0], [a.1 - a.0, y.1 - y.0, c.1 - c.0]),
        );
        nbt
    }

    /// 文字。`inward` はかごの内側から読むもの。
    fn label(
        &self,
        (a, y, c): (f64, f64, f64),
        text: &str,
        size: f64,
        color: &str,
        inward: bool,
        tags: &[&str],
    ) -> Nbt {
        let side = if inward { -1.0 } else { 1.0 };
        let mut nbt = self.part(tags, if inward { 180.0 } else { 0.0 }, &[]);
        put(
            &mut nbt,
            "id",
            Value::String("minecraft:text_display".into()),
        );
        let json = serde_json::json!({ "text": text, "color": color }).to_string();
        put(&mut nbt, "text", Value::String(json));
        put(&mut nbt, "background", Value::Int(0));
        put(&mut nbt, "brightness", brightness(15));
        put(
            &mut nbt,
            "transformation",
            transformation([a * side, y, c * side], [size; 3]),
        );
        nbt
    }

    /// 両開きの扉。まん中に縦長の窓がある。`floor` は階で、かごの扉は -1。
    fn leaves(&self, y: f64, c: Span, floor: i32) -> Vec<Nbt> {
        const EDGE: f64 = 0.004;
        let mut out = Vec::new();
        for (from, slide) in [(0.0, 0.96), (-1.0, -0.96)] {
            for (x, up, thin, block) in [
                ((0.0 + EDGE, 0.35), (0.0, 2.6), 0.0, IRON),
                ((0.65, 1.0 - EDGE), (0.0, 2.6), 0.0, IRON),
                ((0.35, 0.65), (0.0, 0.5), 0.0, IRON),
                ((0.35, 0.65), (2.2, 2.6), 0.0, IRON),
                ((0.35, 0.65), (0.5, 2.2), 0.015, "light_gray_stained_glass"),
            ] {
                let a = (from + x.0, from + x.1);
                out.push(self.slab(
                    (a, (y + up.0 + 0.01, y + up.1), (c.0 + thin, c.1 - thin)),
                    block,
                    12,
                    &["arnis.lift_leaf"],
                    &[
                        ("floor", Value::Int(floor)),
                        ("shut", Value::Float(a.0 as f32)),
                        ("open", Value::Float((a.0 + slide) as f32)),
                    ],
                ));
            }
        }
        out
    }

    /// 操作盤のボタン。(階, 文字, かごの床からの高さ)。階0は「開」。
    fn buttons(&self) -> Vec<(i32, String, f64)> {
        let floors = (1..=self.floors.len() as i32)
            .map(|f| (f, f.to_string(), 1.12 + PANEL_PITCH * f64::from(f - 1)));
        std::iter::once((0, "開".to_string(), 0.82))
            .chain(floors)
            .collect()
    }

    /// かごの部品。根元のエンティティに全部乗せて、1つの命令で動かす。
    fn car(&self) -> Vec<Nbt> {
        let y = SEAT;
        let plain = |a: Span, up: Span, c: Span, block: &str, light: i32| {
            self.slab((a, (y + up.0, y + up.1), c), block, light, &[], &[])
        };
        let (wall, jamb) = ((0.0, 2.9), (1.34, 1.38));
        let mut car = vec![
            plain(
                (-2.0, 2.0),
                (-0.1, 0.015),
                (-1.5, 1.5),
                "light_gray_concrete",
                11,
            ),
            plain((-2.0, 2.0), (2.9, 3.0), (-1.5, 1.5), WHITE, 14),
            plain((-2.0, -1.95), wall, (-1.5, 1.5), WHITE, 11),
            plain((1.95, 2.0), wall, (-1.5, 1.5), WHITE, 11),
            plain((-1.95, 1.95), wall, (-1.5, -1.45), WHITE, 11),
            // 手すり。
            plain((-1.85, 1.85), (0.9, 0.96), (-1.4, -1.34), RAIL, 14),
            plain((-1.9, -1.84), (0.9, 0.96), (-1.2, 1.2), RAIL, 14),
            plain((1.84, 1.9), (0.9, 0.96), (-1.2, 1.2), RAIL, 14),
            // 扉のまわり。
            plain((-1.95, -1.0), wall, jamb, IRON, 13),
            plain((1.0, 1.95), wall, jamb, IRON, 13),
            plain((-1.0, 1.0), (2.6, 2.9), jamb, IRON, 13),
            plain((-0.45, 0.45), (2.62, 2.88), (1.31, 1.34), BLACK, 4),
        ];
        for a in [-1.0, 1.0] {
            let lamp = (a - 0.35, a + 0.35);
            car.push(plain(
                lamp,
                (2.87, 2.9),
                (-1.1, 1.1),
                "pearlescent_froglight",
                15,
            ));
        }
        car.extend(self.leaves(y, (1.41, 1.46), -1));
        car.push(self.label(
            (0.0, y + 2.63, 1.30),
            "　 1",
            0.9,
            SIGN_COLOR,
            true,
            &["arnis.lift_sign"],
        ));
        let top = 1.36 + PANEL_PITCH * self.floors.len() as f64;
        car.push(plain(
            (PANEL - 0.22, PANEL + 0.22),
            (0.72, top),
            (1.31, 1.34),
            BLACK,
            8,
        ));
        for (floor, text, up) in self.buttons() {
            let (block, tags): (&str, &[&str]) = match floor {
                0 => ("lime_concrete", &[]),
                _ => (WHITE, &["arnis.lift_lamp"]),
            };
            car.push(self.slab(
                (
                    (PANEL - 0.1, PANEL + 0.1),
                    (y + up, y + up + 0.2),
                    (1.285, 1.31),
                ),
                block,
                12,
                tags,
                &[("floor", Value::Int(floor))],
            ));
            car.push(self.label((PANEL, y + up + 0.03, 1.28), &text, 0.6, "black", true, &[]));
        }
        car
    }

    /// 1つの階の、扉・呼びボタン・階の表示。
    fn landing(&self, floor: i32) -> Vec<Nbt> {
        let plain = |a: Span, y: Span, c: Span, block: &str, light: i32| {
            self.slab((a, y, c), block, light, &[], &[])
        };
        let mut out = self.leaves(0.0, (1.95, 2.05), floor);
        out.extend([
            plain((-1.0, 1.0), (2.6, 3.0), (1.9, 2.1), IRON, 12),
            plain((1.36, 1.64), (0.95, 1.5), (2.5, 2.53), BLACK, 6),
            self.slab(
                ((1.43, 1.57), (1.15, 1.29), (2.53, 2.55)),
                WHITE,
                12,
                &["arnis.lift_lamp"],
                &[("floor", Value::Int(floor))],
            ),
            plain((-0.45, 0.45), (2.66, 2.94), (2.1, 2.13), BLACK, 4),
            self.label(
                (0.0, 2.67, 2.14),
                "　 1",
                0.95,
                SIGN_COLOR,
                false,
                &["arnis.lift_sign"],
            ),
        ]);
        out
    }

    /// 押せる所。
    fn pressable(&self, tags: &[&str], size: (f64, f64), data: &[(&str, Value)]) -> Nbt {
        let mut nbt = self.part(tags, 0.0, data);
        put(&mut nbt, "width", Value::Float(size.0 as f32));
        put(&mut nbt, "height", Value::Float(size.1 as f32));
        // 押すと腕を振る。
        put(&mut nbt, "response", Value::Byte(1));
        nbt
    }

    pub(crate) fn render(&self, editor: &mut WorldEditor) {
        let mut seed = i64::from(self.number) << 16;
        let mut spawn = |id: &str, (a, y, c): (f64, f64, f64), nbt: Nbt| {
            let (x, z) = self.at(a, c);
            let cell = (x.floor() as i32, z.floor() as i32);
            seed += 1;
            // となりのタイルの分は、となりが置く。
            if editor.owns(cell.0, cell.1) && editor.in_bounds(cell.0, cell.1) {
                editor.add_entity_exact(&format!("minecraft:{id}"), x, y, z, seed, nbt);
            }
        };
        let ground = f64::from(self.floors[0]);

        // かごは1階で待つ。
        let side = if self.out.0 == 0 {
            "arnis.lift_ns"
        } else {
            "arnis.lift_ew"
        };
        let start = [("floor", Value::Int(1)), ("y", Value::Double(ground))];
        let mut root = self.part(&["arnis.lift_car", side], 0.0, &start);
        put(&mut root, "teleport_duration", Value::Int(2));
        let parts = self.car().into_iter().map(Value::Compound).collect();
        put(&mut root, "Passengers", Value::List(parts));
        spawn("item_display", (0.0, ground - SEAT, 0.0), root);
        for (floor, _, up) in self.buttons() {
            let (up, c) = (up - 0.04, 1.25);
            let nbt = self.pressable(
                &["arnis.lift_button", "arnis.lift_inside"],
                (0.3, 0.28),
                &[
                    ("floor", Value::Int(floor)),
                    // 動くかごに付いていくための、根元からの位置。
                    ("a", Value::Double(PANEL)),
                    ("b", Value::Double(SEAT + up)),
                    ("c", Value::Double(c)),
                ],
            );
            spawn("interaction", (PANEL, ground + up, c), nbt);
        }

        for (i, &y) in self.floors.iter().enumerate() {
            let (floor, y) = (i as i32 + 1, f64::from(y));
            let about = [
                ("floor", Value::Int(floor)),
                ("y", Value::Double(y)),
                ("label", Value::String(floor.to_string())),
            ];
            let marker = self.part(&["arnis.lift_floor"], 0.0, &about);
            spawn("marker", (0.0, y, 0.0), marker);
            for mut nbt in self.landing(floor) {
                let Some(Value::String(id)) = nbt.remove("id") else {
                    continue;
                };
                let id = id.trim_start_matches("minecraft:");
                spawn(id, (0.0, y, 0.0), nbt);
            }
            let call = self.pressable(
                &["arnis.lift_button"],
                (0.5, 0.6),
                &[("floor", Value::Int(floor))],
            );
            spawn("interaction", (1.5, y + 0.95, 2.55), call);
        }
    }
}

fn brightness(level: i32) -> Value {
    compound([("sky", Value::Int(level)), ("block", Value::Int(level))])
}

#[cfg(test)]
mod tests;
