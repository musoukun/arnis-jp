"""
地下鉄の入り口の設計。写真を見て ★ を埋める（型の選び方と項目の意味は references/subway_entrance.md）。
写真: ★ <パス>
"""

import subway_entrance as S

E = S.load(__NODE__)            # 位置・向き・大きさは、arnis が書いた控えから読む

# ★ 写真で決める。書かない項目は型の既定（scripts/subway_entrance.py の STYLES と COMMON）
LOOK = dict(
    style=__STYLE__,            # ★ canopy / stone / glass / elevator
    sign="arnis",               # ★ 写真の会社の看板: osaka_metro / tokyo_metro。分からなければ、架空の arnis のまま
    # half=3, length=12,        # 大きさ（真ん中から側面まで・奥行き）
    # wall="quartz_bricks",     # 壁・低い塀
    # roof="iron_block",
)

# ★ 看板。写真の文字と色を読んで書く（line は路線の名前、code は駅の番号、color は路線の色）
TEXT = dict(station=__STATION__, roman="", exit=__EXIT__, line="", code="", color=(200, 30, 45))
CAMERA_BACK = 8                 # 絵のカメラが離れる距離。となりの建物の中に入ったら小さくする

# ---- ここから下は変えない ----
WAY = S.WAY_ID
GROUND = E.ground
Y_TOP = max(-30, E.ground + 20)
STACK, ROOF, WINDOW_FACES = ["solid"], {"type": "flat"}, set()
SIGN_BACKING = dict.fromkeys(S.SIGN_NAMES)
OVER_STAIRS = {"exit"}           # 階段の穴の上にある看板。低い所にあってもよい


def footprint(geo):
    cells = S.footprint(E, LOOK)
    return cells, set(cells)


def site_cells(geo):
    return S.site_cells(geo, E, LOOK)


def signs(geo):
    return S.signs(E, LOOK)


def sign_images():
    return S.sign_images(E, LOOK, TEXT)


def cameras(geo):
    return S.cameras(E, LOOK, CAMERA_BACK)


def sections(geo):
    return S.sections(E, LOOK)


def extras(c):
    S.build(c, E, LOOK)
