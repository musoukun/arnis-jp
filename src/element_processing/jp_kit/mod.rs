//! arnis-jp: 日本の街でだけ使う、道まわりの素材。
//!
//! | 素材 | モジュール | 本体側の呼び出し |
//! |---|---|---|
//! | 押しボタン付きの信号機 | [`signals`] | `traffic_lights.rs` の `SignalIndex::place` |
//! | 腕の付いた街灯 | [`street_lamps`] | `highways.rs` の `place_street_lamp` / `drop_lamps_in_water` |
//! | 歩道橋の水流エレベーター | [`water_lift`] | `data_processing.rs` の [`JpKit::render`] |
//! | エレベーターの入り口 | [`lift_entrance`] | なし（`water_lift` が1階の口に付ける） |
//! | 地下鉄の入り口 | [`subway_entrances`] | `stations.rs` |
//!
//! 日本かどうかは [`applies`] の1か所で決める。日本なら [`JpKit`] を作って `WorldEditor` に渡し、
//! 本体は `editor.jp_kit()` があるときだけこちらの形を使う。無ければ upstream の形のまま。
//! どこに置くか（信号の柱の位置、街灯の点など）は upstream が決め、ここは形だけを受け持つ。

pub(crate) mod letters;
pub(crate) mod lift_entrance;
pub(crate) mod signals;
pub(crate) mod street_lamps;
pub(crate) mod subway_entrances;
pub(crate) mod water_lift;

use crate::args::GenerationMode;
use crate::decals::region::SignRegion;
use crate::osm_parser::ProcessedElement;
use crate::world_editor::{WorldEditor, WorldFormat};
use fnv::FnvHashSet;
use water_lift::WaterLift;

/// 日本の素材を使う生成か。設計図モードは街の小物を置かないので使わない。
pub(crate) fn applies(region: SignRegion, mode: GenerationMode) -> bool {
    region == SignRegion::Japan && mode != GenerationMode::Blueprint
}

/// 日本の素材一式。生成の始めに一度作り、全部のタイルで同じものを使う。
pub(crate) struct JpKit {
    /// ワールドの縮尺（1m が何マスか）。信号機の大きさに使う。
    pub(crate) scale: f64,
    lifts: Vec<WaterLift>,
}

/// 水流エレベーターを建てる形式か。気泡柱は Java 版の形で書く。
fn builds_lifts(editor: &WorldEditor) -> bool {
    editor.format() == WorldFormat::JavaAnvil
}

/// 水流エレベーターが受け持つ、歩道橋のエレベーターの点。
pub(crate) fn bridge_lifts(editor: &WorldEditor, elements: &[ProcessedElement]) -> FnvHashSet<u64> {
    if !builds_lifts(editor) {
        return FnvHashSet::default();
    }
    water_lift::bridge_lift_nodes(elements)
}

impl JpKit {
    pub(crate) fn plan(
        elements: &[ProcessedElement],
        site: &water_lift::Site<'_>,
        scale: f64,
    ) -> Self {
        let lifts = if builds_lifts(site.editor) {
            water_lift::plan(elements, site, scale)
        } else {
            Vec::new()
        };
        Self { scale, lifts }
    }

    /// 点や線ごとの処理では建てられない素材を、ほかの物を置き終わったあとに建てる。
    pub(crate) fn render(&self, editor: &mut WorldEditor) {
        for lift in &self.lifts {
            water_lift::render(editor, lift);
        }
    }
}
