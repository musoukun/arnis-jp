//! arnis-jp: 看板の1行の文字。収録フォントに漢字が無いので、ゲームの文字表示（`text_display`）で書く。

use super::super::stations::Xz;
use crate::world_editor::WorldEditor;
use fastnbt::Value;
use std::collections::HashMap;

/// 看板の面に書く1行。
pub(crate) struct Line<'a> {
    pub(crate) text: &'a str,
    pub(crate) color: &'a str,
    /// 書ける幅と高さ（ブロック）。はみ出さない一番大きい字で書く。
    pub(crate) width: f64,
    pub(crate) high: f64,
}

/// (x, y, z) を文字の場所の下の真ん中として、`out`（面から外への向き）から読めるように書く。
pub(crate) fn write(
    editor: &mut WorldEditor,
    (x, y, z): (f64, f64, f64),
    out: Xz,
    line: &Line<'_>,
    seed: i64,
) {
    // ゲームの文字は、倍率1で全角9・半角6・行の高さ10。40で1ブロック。
    let units: i32 = line
        .text
        .chars()
        .map(|c| if c.is_ascii() { 6 } else { 9 })
        .sum();
    let scale = (line.width * 40.0 / f64::from(units)).min(line.high * 0.8 * 40.0 / 10.0);
    let y = y + (line.high - scale * 10.0 / 40.0) / 2.0;
    let yaw = match out {
        (0, -1) => 180.0,
        (0, 1) => 0.0,
        (-1, 0) => 90.0,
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
    let json = serde_json::json!({ "text": line.text, "color": line.color }).to_string();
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
    editor.add_entity_exact("minecraft:text_display", x, y, z, seed, extra);
}
