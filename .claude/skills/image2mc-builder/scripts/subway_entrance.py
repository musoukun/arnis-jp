"""
地下鉄の入り口（歩道の小さな上屋・エレベーターの塔）を、写真に合わせて作り直すための部品。
使い方と型の選び方は references/subway_entrance.md。

  python subway_entrance.py list              … ワールドにある入り口の一覧（arnis が書いた subway_entrances.json）
  python subway_entrance.py new <設計名> <番号> … 作業フォルダの designs/<設計名>.py に、設計のひな形を作る
  そのあとは、ほかの建物と同じ:  python run.py <設計名> preview / check / build

位置は (j, l) で書く。j は正面から奥へ、l は奥を向いて右へ（真ん中が 0）。高さ up は歩道が 0。
地面より下（arnis が掘った階段と踊り場）には触らない。
"""

import json
import math
import sys
from dataclasses import dataclass, field

import config

FACING = {(0, -1): "north", (0, 1): "south", (-1, 0): "west", (1, 0): "east"}
WAY_ID = -1          # 上屋の外形を、OSM の建物のように扱うための仮の番号

# 型ごとの作りは、写真から読んだもの。設計の LOOK に書いた項目だけが、これを上書きする
STYLES = {
    # 大阪メトロ なかもず駅1番: 明るい金属の厚い屋根が前と左右に張り出し、細い柱で受ける。白いタイルの低い塀に手すり、
    # 塀の前の端だけ赤いレンガ。奥の壁いっぱいの縦格子。屋根の上に細い柱と四角い標識。前に1段の踏み台
    "canopy": dict(half=None, length=None, eave_front=1, eave_side=1, beacon=True, step=True,
                   wall="quartz_bricks", foot="bricks", post="andesite_wall", rail="iron_bars", frame="smooth_stone",
                   louver="iron_bars", louver_back="black_concrete", roof="iron_block", step_slab="smooth_quartz_slab",
                   panel="white_concrete"),
    # 東京メトロ 茅場町駅: 四角い石のタイルの箱。側面の前寄りに横長の窓。開口の上に黒い羽根板、その前にガラスのひさし、
    # いちばん上に白く光る大きな看板の箱（左の面は路線の色）
    "stone": dict(half=None, length=None, eave_front=1, eave_side=0, wall="polished_andesite", glass="glass_pane",
                  louver="nether_brick_fence", louver_back="black_concrete", canopy="glass", roof="polished_andesite",
                  panel="white_concrete"),
    # 東京メトロ 日本橋駅A13: 前へ倒れた金属の枠。腰までの金属の壁の上はガラスで、斜めの桟が入る。屋根は奥へ下がり、
    # 屋根の横に水色の四角い標識
    "glass": dict(half=None, length=None, eave_front=1, eave_side=0, beacon=True, wall="light_gray_concrete",
                  glass="glass_pane", roof="light_gray_concrete",
                  roof_slab="polished_andesite_slab", brace="polished_andesite_stairs",
                  panel="white_concrete"),
    # 大阪メトロ なかもず駅のエレベーター: 角を落とした金属の塔。上半分は明るい板、下は少し暗い板。
    # 両開きの扉の右に操作盤と案内、上に濃い色の駅名の帯、右の角にエレベーターの印。前に赤い植え込み
    "elevator": dict(half=None, length=None, eave_front=0, eave_side=0, wall="polished_andesite",
                     glass="gray_stained_glass", roof="smooth_stone", planter=False, bush="nether_wart_block",
                     planter_edge="stone_brick_slab", panel="black_concrete"),
}
# 看板は会社ごとに違うので、上屋の型とは別に選ぶ。会社が分からない時は、架空の Arnis の看板にする
SIGNS = {"arnis": "green_concrete", "osaka_metro": "blue_concrete", "tokyo_metro": "light_blue_concrete"}   # 名前 → 標識のブロック
COMMON = dict(sign="arnis", beacon_color=None, light="sea_lantern", floor="polished_andesite", tactile="bamboo_planks")
HEIGHT = 4           # 歩道から屋根の下まで。人（1.8マス）の2倍ちょっと
SIGN_NAMES = ("name", "exit", "beacon", "beacon_side", "poster", "lift")


@dataclass
class Entrance:
    front: tuple            # 正面の列の真ん中 (x, z)
    inward: tuple           # 奥への向き（階段を下りる向き）
    half_width: int = 2     # 真ん中から側面の壁まで
    length: int = 9
    ground: int = -62       # 歩道の Y
    steps: int = 0
    linked_to_platform: bool = False
    style: str = "canopy"
    osm_node: int = 0
    label: list = field(default_factory=list)
    replaced_buildings: list = field(default_factory=list)

    def __post_init__(self):
        self.front, self.inward = tuple(self.front), tuple(self.inward)
        self.right = (-self.inward[1], self.inward[0])

    @property
    def stairs(self):
        return self.steps > 0 or self.linked_to_platform

    @property
    def facing(self):
        """看板が向く方角（入り口に入る人の方）。"""
        return FACING[(-self.inward[0], -self.inward[1])]

    def at(self, j, l):
        return (self.front[0] + self.inward[0] * j + self.right[0] * l,
                self.front[1] + self.inward[1] * j + self.right[1] * l)

    def rect(self, half, length, front=0, side=0, back=0):
        return {self.at(j, l) for j in range(-front, length + back) for l in range(-half - side, half + side + 1)}


def load_all():
    path = config.world() / "subway_entrances.json"
    if not path.exists():
        sys.exit(f"{path} がありません。入り口の自動生成に対応した arnis で作ったワールドではないか、入り口が無い範囲です")
    return [Entrance(**e) for e in json.loads(path.read_text(encoding="utf-8"))]


def load(node):
    """OSM の点の番号で1つ選ぶ。"""
    for e in load_all():
        if e.osm_node == node:
            return e
    sys.exit(f"入り口 {node} がワールドの控えにありません。subway_entrance.py list で確かめてください")


def look_of(e, look):
    """型の既定に、設計の LOOK を重ねる。知らない項目は止める（書き間違いが黙って無視されないように）。"""
    style = look.get("style") or e.style
    if style not in STYLES:
        sys.exit(f"型 {style} はありません（{', '.join(STYLES)}）")
    out = {**COMMON, **STYLES[style], "style": style}
    unknown = set(look) - set(out)
    if unknown:
        sys.exit(f"LOOK に知らない項目があります: {', '.join(sorted(unknown))}")
    out.update({k: v for k, v in look.items() if k != "style"})
    if out["sign"] not in SIGNS:
        sys.exit(f"看板 {out['sign']} はありません（{', '.join(SIGNS)}）")
    out["beacon_color"] = out["beacon_color"] or SIGNS[out["sign"]]
    out["half"] = out["half"] or e.half_width
    out["length"] = out["length"] or e.length
    if e.stairs and (out["half"] < e.half_width or out["length"] < e.length):
        sys.exit(f"half は {e.half_width} 以上、length は {e.length} 以上にする（小さくすると、階段の穴が上屋からはみ出す）")
    return out


# ---------------- 設計（run.py が読む関数）の中身 ----------------

def footprint(e, look):
    k = look_of(e, look)
    return e.rect(k["half"], k["length"])


def register(geo, e, look):
    """上屋の外形を geo に足す。OSM には入り口の点しか無いので、建物の道具が読める四角にする。"""
    cells = footprint(e, look)
    x0, x1 = min(x for x, _ in cells), max(x for x, _ in cells) + 1
    z0, z1 = min(z for _, z in cells), max(z for _, z in cells) + 1
    m = geo.m
    ids = []
    for i, (x, z) in enumerate([(x0, z0), (x1, z0), (x1, z1), (x0, z1)]):
        geo.nodes[WAY_ID - 1 - i] = {"id": WAY_ID - 1 - i,
                                     "lat": m["min_lat"] + (1 - z / m["scale_factor_z"]) * m["len_lat"],
                                     "lon": m["min_lng"] + x / m["scale_factor_x"] * m["len_lng"]}
        ids.append(WAY_ID - 1 - i)
    geo.ways[WAY_ID] = {"id": WAY_ID, "nodes": ids + ids[:1], "tags": {}}


def site_cells(geo, e, look):
    """施工してよい範囲: 上屋と、軒・点字ブロックのまわり。となりの建物は入れない。"""
    from parcel import cells_in
    register(geo, e, look)
    k = look_of(e, look)
    site = e.rect(k["half"], k["length"], front=6 if k.get("planter") else 2, side=max(1, k["eave_side"]), back=1)
    xs, zs = [x for x, _ in site], [z for _, z in site]
    for wid, w in geo.ways.items():
        if wid == WAY_ID or wid in e.replaced_buildings or "building" not in (w.get("tags") or {}):
            continue
        poly = geo.polygon(wid)
        if (max(p[0] for p in poly) < min(xs) or min(p[0] for p in poly) > max(xs) + 1
                or max(p[1] for p in poly) < min(zs) or min(p[1] for p in poly) > max(zs) + 1):
            continue
        site -= cells_in(poly) - footprint(e, look)
    return site


def sign_specs(e, look):
    """看板の表。名前 → (列, 行, 支えのマスの左上 (j, l, up), 向き, 支えのブロック)。支えの1マス外に額縁が付く。"""
    k = look_of(e, look)
    h, last, top, ahead = k["half"], k["length"] - 1, HEIGHT, "front"
    wide = 2 * h - 1
    if k["style"] == "canopy":
        out = {"name": (wide, 1, (1, 1 - h, top), ahead, k["panel"]), "exit": (1, 1, (last, 0, 1), ahead, None)}
        if k["beacon"]:
            out["beacon"] = (1, 1, (1, 0, top + 4), ahead, k["beacon_color"])
        return out
    if k["style"] == "stone":
        return {"name": (2 * h + 1, 2, (0, -h, top + 2), ahead, k["panel"])}
    if k["style"] == "glass":
        out = {"name": (wide, 1, (0, 1 - h, top), ahead, k["panel"])}
        if k["beacon"]:
            out["beacon"] = (1, 1, (3, h, top + 2), ahead, k["beacon_color"])
            out["beacon_side"] = (1, 1, (3, h, top + 2), "right", None)
        return out
    return {"name": (3, 1, (0, -1, 3), ahead, k["panel"]), "poster": (1, 1, (0, 1, 2), ahead, None),
            "lift": (1, 1, (1, h, 2), ahead, None)}


def signs(e, look):
    """額縁の表（run.py の形）。左上のマスは、読む人から見て左の端。"""
    out = []
    for name, (cols, rows, (j, l, up), side, _) in sign_specs(e, look).items():
        x, z = e.at(j - 1, l) if side == "front" else e.at(j, l + 1)
        out.append((name, cols, rows, (x, e.ground + up, z), e.facing if side == "front" else FACING[e.right]))
    return out


def sign_images(e, look, text):
    """看板の絵。text は設計の TEXT（写真から読んだ文字と色）。"""
    import sign_art as A
    k = look_of(e, look)
    t = {"station": "", "roman": "", "exit": "", "line": "", "code": "", "color": (200, 30, 45), **text}
    no = t["exit"].replace("番出口", "").replace("出口", "")
    spec, out = sign_specs(e, look), {}
    for name, (cols, rows, *_) in spec.items():
        if name == "name":
            out[name] = name_board(k["sign"], cols, rows, t, no, dark=k["style"] == "elevator")
        elif name == "exit":
            items = [("circle", (.5, .5, .3), "white"), ("text", (.25, .22, .75, .78), no, "black")] if no else []
            out[name] = A.shapes(1, 1, (35, 35, 38), items)
        elif name.startswith("beacon") and k["sign"] == "arnis":
            out[name] = arnis_mark()
        elif name.startswith("beacon") and k["sign"] == "osaka_metro":   # 白い枠の青地に、トンネルから出てくる電車
            blue = (30, 55, 165)
            out[name] = A.shapes(1, 1, "white", [
                ("rect", (.05, .05, .95, .95), blue), ("rect", (.2, .2, .8, .82), "white"),
                ("circle", (.5, .52, .24), blue), ("rect", (.26, .52, .74, .82), blue),
                ("circle", (.5, .5, .17), "white"), ("rect", (.33, .5, .67, .74), "white"),
                ("rect", (.37, .44, .48, .56), blue), ("rect", (.52, .44, .63, .56), blue),
                ("rect", (.4, .63, .6, .67), blue)])
        elif name.startswith("beacon"):                        # 水色の地に、白い線の輪が2つ並ぶ印
            out[name] = A.shapes(1, 1, (0, 155, 215), [
                ("circle", (.33, .45, .17), "white", 10), ("circle", (.67, .45, .17), "white", 10),
                ("poly", [(.24, .58), (.5, .84), (.76, .58), (.68, .54), (.5, .72), (.32, .54)], "white")])
        elif name == "poster":
            out[name] = A.shapes(1, 1, (240, 240, 238), [("rect", (0, 0, 1, .2), t["color"])] + [
                ("rect", (.12, y, .88, y + .035), (120, 120, 125)) for y in (.3, .4, .5, .6, .7, .8)])
        else:                                                  # エレベーターの印（上下の矢印と人）
            people = [i for x in (.3, .5, .7) for i in
                      (("circle", (x, .5, .055), "white"), ("rect", (x - .055, .57, x + .055, .8), "white"))]
            out[name] = A.shapes(1, 1, (25, 25, 28), [
                ("poly", [(.3, .32), (.4, .14), (.5, .32)], "white"), ("poly", [(.52, .14), (.72, .14), (.62, .32)], "white"),
                ("rect", (.16, .4, .84, .43), "white"), *people])
    return out


def arnis_mark():
    """架空の「Arnis の地下鉄」の印。arnis の自動生成と同じ絵を使う。"""
    from PIL import Image
    return Image.open(config.ASSETS.parents[3] / "assets/decorations/pictograms/arnis_subway.png").convert("RGBA")


def name_board(sign, cols, rows, t, no, dark=False):
    """駅名の看板の絵。並びは会社ごとに、写真の看板から読んだもの。dark はエレベーターの扉の上の、濃い色の帯。"""
    import sign_art as A
    red, black = t["color"], (38, 38, 42)
    bg, fg = (black, "white") if dark else ("white", "black")
    if sign == "arnis":            # 左の端に印、残りに駅名と出口の番号
        w = rows / cols if rows == 1 else .28
        items = [("text", (w + .02, .06, .98, .62), t["station"], fg),
                 ("text", (w + .02, .64, .98, .95), t["exit"] or t["roman"] or "ARNIS SUBWAY", fg)]
        img = A.shapes(cols, rows, bg, items)
        side = min(int(img.width * w), img.height)
        img.paste(arnis_mark().resize((side, side)), (0, (img.height - side) // 2))
        return img
    if sign == "osaka_metro" and dark:
        items = [("rect", (0, 0, .2, 1), (30, 35, 95)), ("text", (.03, .1, .17, .9), "M", "white"),
                 ("text", (.22, .1, .72, .66), t["station"], fg), ("text", (.22, .66, .72, .94), t["roman"], fg)]
        if t["line"]:
            items += [("rect", (.75, .12, .98, .88), red), ("text", (.76, .2, .97, .8), t["line"], "white")]
        return A.shapes(cols, rows, bg, items)
    if sign == "osaka_metro":      # 左は黒地に路線の印と路線名、右は白地に駅名と丸い番号
        items = [("rect", (0, 0, .5, 1), black), ("rect", (.2, .06, .31, .94), red),
                 ("circle", (.255, .45, .26), "white"), ("rect", (.23, .4, .28, .56), red),
                 ("text", (.31, .25, .5, .75), t["line"], red),
                 ("text", (.5, .08, .57, .4), t["code"], red),
                 ("text", (.56, .08, .86, .68), t["station"], fg), ("text", (.56, .68, .86, .96), t["roman"], fg)]
        if no:
            items += [("circle", (.93, .36, .29), "black"), ("text", (.88, .1, .98, .62), no, "white"),
                      ("text", (.86, .68, 1, .95), "出入口", fg)]
        return A.shapes(cols, rows, bg, items)
    if rows > 1:                   # 東京メトロの光る箱。左上に青い会社名、真ん中に大きな駅名
        return A.shapes(cols, rows, bg, [
            ("rect", (0, 0, .34, .42), (35, 75, 150)), ("text", (.01, .03, .33, .25), "東京メトロ", "white"),
            ("text", (.01, .23, .33, .4), "Tokyo Metro", "white"), ("text", (.4, .06, .98, .36), t["exit"], (90, 90, 95)),
            ("text", (.1, .4, .9, .82), t["station"], fg), ("text", (.2, .8, .8, .98), t["roman"], fg)])
    items = [("rect", (0, 0, .07, 1), (0, 155, 215)), ("text", (.08, .06, .34, .42), "東京メトロ", (0, 120, 200)),
             ("text", (.08, .45, .34, .95), t["code"], (140, 140, 145)),      # 左の端に水色の帯、右の端に出口の番号
             ("text", (.35, .04, .8, .68), t["station"], fg), ("text", (.35, .68, .8, .96), t["roman"], fg)]
    if no:
        items += [("circle", (.9, .5, .4), (110, 110, 115), 6), ("text", (.83, .24, .97, .76), no, fg)]
    return A.shapes(cols, rows, bg, items)


def cameras(e, look, back=8):
    """斜め前・正面・横（人の目の高さ）と、上から見下ろす絵。back は離れる距離。となりの建物が近くて
    カメラが壁に入る時は、設計の CAMERA_BACK を小さくする。"""
    k = look_of(e, look)

    def cam(j, l, up, tj, tup, **kw):
        (x, z), (tx, tz) = e.at(j, l), e.at(tj, 0)
        dx, dz = tx - x, tz - z
        return dict(rel_pos=(x + .5, up, z + .5), yaw=round(math.degrees(math.atan2(-dx, dz)), 1),
                    pitch=round(math.degrees(math.atan2(up - tup, math.hypot(dx, dz))), 1), vfov=65, **kw)
    n, h = k["length"], k["half"]
    return {"street": cam(1 - back, -h - back / 2, 2.6, n / 3, 2.8), "front": cam(-back, 0, 2.6, 0, 2.8),
            "side": cam(n / 2, h + back + 2, 2.6, n / 2, 2.8), "above": cam(-back, h + back - 1, 11, n / 2, 2)}


def sections(e, look):
    """真ん中を縦に切った断面。"""
    x, z = e.front
    return [("真ん中", "z", z) if e.inward[0] else ("真ん中", "x", x)]


def build(c, e, look):
    """上屋を組み立てる。設計の extras(c) から呼ぶ。"""
    k = look_of(e, look)
    h, n = k["half"], k["length"]
    c.B.clear()      # 共通の組み立て（床・壁・天井）は階段の穴をふさぐので使わず、上屋だけを置く

    def put(j, l, up, s):
        x, z = e.at(j, l)
        if s and (x, z) in c.site:
            c.put(x, e.ground + up, z, s)

    # 床。階段の穴は arnis が作ったまま残す（縁は床で覆う。上屋を広げた時に、元の壁の上端が見えるため）
    hole = e.rect(e.half_width - 1, e.length) if e.stairs else set()
    for j in range(n):
        for l in range(-h, h + 1):
            if e.at(j, l) not in hole:
                put(j, l, 0, k["floor"])
    step = bool(k.get("step"))
    for l in range(-h, h + 1):
        put(-1, l, 0, k["floor"])
        put(-2 if step else -1, l, 0, k["tactile"] if abs(l) < h else k["floor"])
        if step:                                      # 歩道から半マス上がる踏み台
            put(-1, l, 1, k["step_slab"] + "[type=bottom]")
    {"canopy": _canopy, "stone": _stone, "glass": _glass, "elevator": _elevator}[k["style"]](put, k, h, n - 1, e)
    for cols, rows, (j, l, up), side, block in sign_specs(e, look).values():       # 看板の裏の板
        for r in range(rows):
            for i in range(cols):
                put(j, l + i, up - r, block)


def _roof(put, k, h, last, low_from=None):
    """平らな屋根。low_from から奥は、ハーフにして半マス下げる。"""
    for j in range(-k["eave_front"], last + 1):
        for l in range(-h - k["eave_side"], h + k["eave_side"] + 1):
            low = low_from is not None and j >= low_from
            put(j, l, HEIGHT + 1, k["roof_slab"] + "[type=bottom]" if low else k["roof"])


def _canopy(put, k, h, last, e):
    posts = {1, last // 2 + 1, last}
    for l in (-h, h):
        for j in range(last + 1):
            put(j, l, 1, k["foot"] if j == 0 else k["wall"])
            for up in range(2, HEIGHT + 1):
                put(j, l, up, k["post"] if j in posts else k["rail"] if up == 2 and j else None)
    for l in range(1 - h, h):                         # 奥の縦格子。黒い板の1マス手前に格子を立てる
        put(last, l, 1, k["frame"])
        for up in range(2, HEIGHT + 1):
            put(last, l, up, k["louver_back"])
            put(last - 1, l, up, k["louver"])
    _roof(put, k, h, last)
    for j in range(0, last, 4):                       # 軒の裏の横長の明かり
        for l in range(1 - h, h):
            put(j, l, HEIGHT + 1, k["light"])
    if k["beacon"]:
        for up in (2, 3):
            put(1, 0, HEIGHT + up, k["post"])


def _stone(put, k, h, last, e):
    for l in (-h, h):
        for j in range(last + 1):
            for up in range(1, HEIGHT + 1):
                put(j, l, up, k["glass"] if up == HEIGHT - 1 and 2 <= j <= 4 else k["wall"])
    for l in range(1 - h, h):
        for up in range(1, HEIGHT + 1):
            put(last, l, up, k["wall"])
        put(0, l, HEIGHT, k["louver"])                # 開口の上の黒い羽根板
        put(1, l, HEIGHT, k["louver_back"])
    _roof(put, {**k, "eave_front": 0}, h, last)
    for l in range(-h, h + 1):
        put(-1, l, HEIGHT, k["canopy"])               # ガラスのひさし
        put(1, l, HEIGHT + 2, k["panel"])             # 看板の箱の厚み
    for j, up in ((0, 1), (0, 2), (1, 2)):            # 箱の左の面は路線の色
        put(j, -h, HEIGHT + up, k["beacon_color"])
    for j in range(2, last, 2):
        put(j, 0, HEIGHT + 1, k["light"])


def _glass(put, k, h, last, e):
    diagonal = {(1, 2), (2, 3), (3, 4), (last - 1, 4)}   # 斜めの桟 (j, 高さ)。足元が前、頭が奥
    for l in (-h, h):
        for j in range(last + 1):
            for up in range(1, HEIGHT + 1):
                put(j, l, up, k["wall"] if up == 1 or j in (0, last) or (j, up) in diagonal else k["glass"])
        put(-1, l, HEIGHT, f'{k["brace"]}[facing={FACING[e.inward]},half=top]')   # 前へ倒れた枠
    for l in range(1 - h, h):
        for up in range(1, HEIGHT + 1):
            put(last, l, up, k["wall"] if up == 1 else k["glass"])
    _roof(put, k, h, last, low_from=4)
    put(2, 0, HEIGHT + 1, k["light"])


def _elevator(put, k, h, last, e):
    for l in range(-h, h + 1):
        for j in range(last + 1):
            if abs(l) == h and j in (0, last):        # 角を落とす
                continue
            for up in (HEIGHT, HEIGHT + 1):
                put(j, l, up, k["roof"])
            if abs(l) == h or j in (0, last):
                for up in range(1, HEIGHT):
                    window = abs(l) == h and up >= 2 and 2 <= j <= last - 2
                    put(j, l, up, k["glass"] if window else k["wall"])
    for half, up in (("lower", 1), ("upper", 2)):
        for l, hinge in ((-1, "right"), (0, "left")):    # マスの奥側に付ける（手前側だと、落とした角から入れる）
            put(0, l, up, f"iron_door[facing={e.facing},half={half},hinge={hinge}]")
    put(-1, 1, 1, f"stone_button[face=wall,facing={e.facing},powered=false]")
    put(last // 2, 0, HEIGHT, k["light"])
    if k["planter"]:                                  # 扉の前を2マス空けて、低い縁の植え込み
        for j in range(-6, -3):
            for l in range(-1, 2):
                edge = (j, l) != (-5, 0)
                put(j, l, 1, k["planter_edge"] + "[type=bottom]" if edge else k["bush"])


# ---------------- コマンド ----------------

def show():
    side = {"north": "北", "south": "南", "west": "西", "east": "東"}
    for i, e in enumerate(load_all()):
        stairs = "ホームまで続く階段" if e.linked_to_platform else f"{e.steps}段の階段" if e.steps else "階段なし"
        print(f"{i:3d}  {' '.join(e.label) or '（名前なし）'}  型 {e.style}  正面 x={e.front[0]} z={e.front[1]} Y={e.ground}  "
              f"正面は{side[e.facing]}向き  幅{e.half_width * 2 + 1}×奥行き{e.length}  {stairs}  OSM {e.osm_node}")


def new(name, index):
    entrances = load_all()
    if not name.isidentifier():
        sys.exit("設計名は英数字と _ だけにする（Python のファイル名になる）")
    if not 0 <= index < len(entrances):
        sys.exit(f"番号は 0〜{len(entrances) - 1}（subway_entrance.py list の左端）")
    e = entrances[index]
    dst = config.work("designs", f"{name}.py")
    if dst.exists():
        sys.exit(f"{dst} はもうあります。上書きしないので、別の名前にするか、そのファイルを直してください")
    text = (config.ASSETS / "subway_entrance_template.py").read_text(encoding="utf-8")
    exit_no = next((s for s in e.label if s.endswith("出口")), "")
    station = next((s for s in e.label if not s.endswith("出口")), "")
    for key, value in {"__NODE__": str(e.osm_node), "__STYLE__": repr(e.style), "__STATION__": repr(station),
                       "__EXIT__": repr(exit_no)}.items():
        text = text.replace(key, value)
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_text(text, encoding="utf-8")
    print(f"{dst} を作りました。写真を見て ★ を埋めてから、run.py {name} preview")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["list"]:
        show()
    elif len(args) == 3 and args[0] == "new" and args[2].isdigit():
        new(args[1], int(args[2]))
    else:
        sys.exit(__doc__)
