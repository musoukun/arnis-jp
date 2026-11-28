//! arnis-jp: 「体感リアルサイズ」の各調整。
//!
//! Minecraft のプレイヤーから見て実物らしい大きさに感じるよう、arnis-jp が
//! upstream から変えている寸法。項目ごとにオン/オフ（高架は高さ）を選べる。
//!
//! - 道路の幅: upstream が幅を決める実際の幅（m）に、ワールド倍率 × (倍率 − 0.1) を掛ける
//!   （1.4 で 1 車線 3.25m が約 6 マス）。歩道・小道は「倍率 − 0.1」倍（road_width.rs）
//! - 高架の高さ: 1 層ぶんの段差・道路の上の桁下・重なる橋の間 = 6 × 倍率 × 1.2
//!   （1.4 で 10、upstream は 6 ブロック。bridges.rs / highways.rs）
//! - 自転車置き場: 屋根・柱・壁を作らず床だけ
//! - 分割建物: 1 つの建物が複数ポリゴンに分かれているとき、低い側（イオンモールの
//!   先端などのいびつな部分）を大きい側の高さにそろえる
//!
//! 建物の幅・奥行き・高さはもともとワールド倍率どおりに広がるので、ここでは扱わない。
//! 道路・高架などの処理の奥まで引数を通さずに済むよう、生成の始めに一度だけ
//! `configure` で設定し、各処理は関数で値を読む。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// upstream arnis の高架の段差・桁下
pub const UPSTREAM_ELEVATED_HEIGHT: i32 = 6;

// 生成では必ず `configure` が先に呼ばれる。呼ばれないテストでは upstream の寸法で動かす。
static WIDE_ROADS: AtomicBool = AtomicBool::new(false);
static ELEVATED_HEIGHT: AtomicI32 = AtomicI32::new(UPSTREAM_ELEVATED_HEIGHT);
static BARE_BICYCLE_PARKING: AtomicBool = AtomicBool::new(false);
static FILL_SPLIT_BUILDINGS: AtomicBool = AtomicBool::new(true);

/// 高架 1 層ぶんの高さ。「高架を高くする」がオンなら 6 × ワールド倍率 × ratio を四捨五入
/// （ユーザー 2026-10-05「倍率 1.4 で高架は 10 にしたい」: 6 × 1.4 × 1.2 = 10.08）。オフなら upstream の 6。
pub fn elevated_height_for(tall: bool, scale: f64, ratio: f64) -> i32 {
    if !tall {
        return UPSTREAM_ELEVATED_HEIGHT;
    }
    ((UPSTREAM_ELEVATED_HEIGHT as f64 * scale * ratio).round() as i32).clamp(4, 24)
}

/// 生成を始める前に、CLI / GUI の設定を一度だけ反映する
pub fn configure(args: &crate::args::Args) {
    WIDE_ROADS.store(args.wide_roads, Ordering::Relaxed);
    ELEVATED_HEIGHT.store(
        elevated_height_for(args.tall_elevated, args.scale, args.elevated_ratio),
        Ordering::Relaxed,
    );
    BARE_BICYCLE_PARKING.store(args.bare_bicycle_parking, Ordering::Relaxed);
    FILL_SPLIT_BUILDINGS.store(args.fill_split_buildings, Ordering::Relaxed);
}

/// 高架 1 層ぶんの高さ、道路の上の桁下、上下に重なる橋の間（すべて同じ値）
pub fn elevated_headroom() -> i32 {
    ELEVATED_HEIGHT.load(Ordering::Relaxed)
}

/// 道路の幅に重ねて掛ける倍率「倍率 − 0.1」（建物の幅・奥行きと同じ考え方）。
/// 「道路の幅を広げる」がオフ、またはワールド倍率が 1 以下なら None（upstream どおり）。
fn road_ratio(scale: f64) -> Option<f64> {
    (WIDE_ROADS.load(Ordering::Relaxed) && scale > 1.0).then(|| (scale - 0.1).max(1.0))
}

/// 道路の半幅に掛ける倍率（車線で幅を決めない道: 歩道・小道など、と車線道路の下限）。
pub fn road_width_factor(scale: f64) -> f64 {
    road_ratio(scale).unwrap_or(1.0)
}

/// 車線で幅を決める道の、実際の幅（m）からブロック数への倍率 = ワールド倍率 × (倍率 − 0.1)
/// （ユーザー 2026-10-05「倍率 1.4 で片側1車線は 6 マスが体感に近い」: 3.25 × 1.4 × 1.3 = 5.9）。
/// 「道路の幅を広げる」がオフ、またはワールド倍率が 1 以下なら None（upstream どおり 1m = 1 マス）。
pub fn wide_road_metre_factor(scale: f64) -> Option<f64> {
    road_ratio(scale).map(|ratio| scale * ratio)
}

/// 屋根・柱・壁を省いて床だけにする自転車置き場か
pub fn bare_bicycle_parking(tags: &HashMap<String, String>) -> bool {
    BARE_BICYCLE_PARKING.load(Ordering::Relaxed)
        && (tags.get("amenity").map(String::as_str) == Some("bicycle_parking")
            || tags.contains_key("bicycle_parking"))
}

/// 分割された建物の低い側を、大きい側の高さにそろえるか
pub fn fill_split_buildings() -> bool {
    FILL_SPLIT_BUILDINGS.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevated_height_is_six_times_scale_times_ratio() {
        assert_eq!(elevated_height_for(true, 1.4, 1.2), 10);
        assert_eq!(elevated_height_for(true, 1.3, 1.2), 9);
        assert_eq!(elevated_height_for(true, 1.0, 1.2), 7);
        assert_eq!(
            elevated_height_for(false, 1.4, 1.2),
            UPSTREAM_ELEVATED_HEIGHT
        );
    }
}
