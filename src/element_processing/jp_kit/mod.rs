//! arnis-jp: 日本の街でだけ使う、道まわりの素材。
//!
//! | 素材 | モジュール | 本体側の呼び出し |
//! |---|---|---|
//! | 押しボタン付きの信号機 | [`signals`] | `traffic_lights.rs` の `SignalIndex::place` |
//! | 腕の付いた街灯 | [`street_lamps`] | `highways.rs` の `place_street_lamp` / `drop_lamps_in_water` |
//! | 電柱と電線 | [`utility_poles`] | `power.rs` の `generate_power_nodes` / `generate_power_line` |
//! | 歩道橋のエレベーター | [`bridge_lift`] | `data_processing.rs` の [`JpKit::render`] |
//! | エレベーターのかごと扉 | [`lift_car`] | なし（`bridge_lift` が使う） |
//! | エレベーターの入り口 | [`lift_entrance`] | なし（`bridge_lift` が1階の口に付ける） |
//! | 地下鉄の入り口 | [`subway_entrances`] | `stations.rs` |
//! | 送電鉄塔と送電線 | [`transmission_tower`] | `power.rs` の `generate_power_tower*` / `generate_power_line` |
//!
//! 日本かどうかは [`applies`] の1か所で決める。日本なら [`JpKit`] を作って `WorldEditor` に渡し、
//! 本体は `editor.jp_kit()` があるときだけこちらの形を使う。無ければ upstream の形のまま。
//! どこに置くか（信号の柱の位置、街灯や電柱の点など）は upstream が決め、ここは形だけを受け持つ。

pub(crate) mod bridge_lift;
pub(crate) mod letters;
pub(crate) mod lift_car;
pub(crate) mod lift_entrance;
pub(crate) mod signals;
pub(crate) mod street_lamps;
pub(crate) mod subway_entrances;
pub(crate) mod transmission_tower;
pub(crate) mod utility_poles;

use crate::args::GenerationMode;
use crate::decals::region::SignRegion;
use crate::jp_export::JpGeneration;
use crate::osm_parser::ProcessedElement;
use crate::world_editor::{WorldEditor, WorldFormat};
use bridge_lift::BridgeLift;
use fnv::FnvHashSet;
use transmission_tower::Towers;

/// 日本の素材を使う生成か。設計図モードは街の小物を置かないので使わない。
pub(crate) fn applies(region: SignRegion, mode: GenerationMode) -> bool {
    region == SignRegion::Japan && mode != GenerationMode::Blueprint
}

/// 日本の素材一式。生成の始めに一度作り、全部のタイルで同じものを使う。
pub(crate) struct JpKit {
    /// ワールドの縮尺（1m が何マスか）。信号機の大きさに使う。
    pub(crate) scale: f64,
    /// 電柱ごとの、電線が出ていく向き。
    pub(crate) poles: utility_poles::Poles,
    lifts: Vec<BridgeLift>,
    /// 送電鉄塔の、腕の向きと高さ。
    pub(crate) towers: Towers,
}

/// 歩道橋のエレベーターを建てる形式か。かごは Java 版のデータパックで動く。
fn builds_lifts(editor: &WorldEditor) -> bool {
    editor.format() == WorldFormat::JavaAnvil
}

/// [`bridge_lift`] が受け持つ、歩道橋のエレベーターの点。
pub(crate) fn bridge_lifts(editor: &WorldEditor, elements: &[ProcessedElement]) -> FnvHashSet<u64> {
    if !builds_lifts(editor) {
        return FnvHashSet::default();
    }
    bridge_lift::bridge_lift_nodes(elements)
}

impl JpKit {
    /// `jp` は、外から取った建物の高さ。`pack` は、この生成がデータパックを書くか。書かなければ、動かないエレベーターは建てない。
    pub(crate) fn plan(
        elements: &[ProcessedElement],
        site: &bridge_lift::Site<'_>,
        scale: f64,
        jp: Option<&JpGeneration>,
        pack: bool,
    ) -> Self {
        let lifts = if pack && builds_lifts(site.editor) {
            bridge_lift::plan(elements, site, scale)
        } else {
            Vec::new()
        };
        let poles = utility_poles::Poles::plan(elements);
        Self {
            scale,
            poles,
            lifts,
            towers: Towers::plan(elements, site.editor, scale, jp),
        }
    }

    /// データパックの `lift_jp` が要るか。
    pub(crate) fn has_lifts(&self) -> bool {
        !self.lifts.is_empty()
    }

    /// 点や線ごとの処理では建てられない素材を、ほかの物を置き終わったあとに建てる。
    pub(crate) fn render(&self, editor: &mut WorldEditor) {
        for (lift, number) in self.lifts.iter().zip(1..) {
            bridge_lift::render(editor, lift, number);
        }
    }
}
