//! 決まった入り口（[`Kiosk`]）を、型ごとの形で地上に建てる。

use super::super::letters::{self, Line};
use super::{Kiosk, Style, BAND};
use crate::block_definitions::*;
use crate::decals::DecalKey;
use crate::element_processing::connected_blocks::place_connected;
use crate::element_processing::stations::{
    facing_of, ground_at, put, put_with, slab, stairs, void, StationVoid,
};
use crate::element_processing::structure_kit::{facing_name, with_props};
use crate::world_editor::WorldEditor;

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
    // 白い所の真ん中。左端の1マスは路線の色。帯の面から少し浮かせる。
    let (cx, cz) = k.at(j, 0);
    let out = 0.52;
    let x = f64::from(cx) + 0.5 + 0.5 * f64::from(k.q.0) - out * f64::from(k.e.0);
    let z = f64::from(cz) + 0.5 + 0.5 * f64::from(k.q.1) - out * f64::from(k.e.1);
    let y = f64::from(k.street + up);
    // エレベーターの帯だけは黒地。
    let color = if k.style == Style::Elevator {
        "white"
    } else {
        "black"
    };
    let line = Line {
        text: &text,
        color,
        width: f64::from(2 * reach) - 0.2,
        high,
    };
    letters::write(editor, (x, y, z), (-k.e.0, -k.e.1), &line, k.node as i64);
}
