//! arnis-jp: 日本の街でだけ使う、道まわりの素材。
//!
//! | 素材 | モジュール | 本体側の呼び出し |
//! |---|---|---|
//! | 押しボタン付きの信号機 | [`signals`] | `traffic_lights.rs` の `SignalIndex::place` |
//! | 腕の付いた街灯 | [`street_lamps`] | `highways.rs` の `place_street_lamp` / `drop_lamps_in_water` |
//! | 地下鉄の入り口 | [`subway_entrances`] | `stations.rs` |
//!
//! 日本かどうかは [`applies`] の1か所で決める。日本なら [`JpKit`] を作って `WorldEditor` に渡し、
//! 本体は `editor.jp_kit()` があるときだけこちらの形を使う。無ければ upstream の形のまま。
//! どこに置くか（信号の柱の位置、街灯の点など）は upstream が決め、ここは形だけを受け持つ。

pub(crate) mod letters;
pub(crate) mod signals;
pub(crate) mod street_lamps;
pub(crate) mod subway_entrances;

use crate::args::GenerationMode;
use crate::decals::region::SignRegion;

/// 日本の素材を使う生成か。設計図モードは街の小物を置かないので使わない。
pub(crate) fn applies(region: SignRegion, mode: GenerationMode) -> bool {
    region == SignRegion::Japan && mode != GenerationMode::Blueprint
}

/// 日本の素材一式。生成の始めに一度作り、全部のタイルで同じものを使う。
pub(crate) struct JpKit {
    /// ワールドの縮尺（1m が何マスか）。信号機の大きさに使う。
    pub(crate) scale: f64,
}
