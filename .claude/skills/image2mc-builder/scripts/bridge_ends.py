"""
橋・渡り廊下の端が、つながる相手（建物・別の橋・階段・道・エレベーター）の床まで歩いて届くかを調べる。
実物の橋の先が宙に浮いて終わることは無いので、届かない端は作り忘れとして扱う（references/photo_search.md の「橋・渡り廊下・階段」）。

使い方: python bridge_ends.py <way番号 か x,z> [半径=60] [--osm OSMのJSON]     … 今のワールドの端を全部調べる
run.py の check（build の前にも走る）は、施工で橋の床が消えないか・届いていた端が届かなくならないかを before_after で調べる。
"""

import math
import sys
from collections import Counter, deque
from pathlib import Path

import config
from parcel import OsmGeometry, point_in_polygon
from render import block_boxes
from unbuilt import NEAR, WALK, Area, edge_distance, is_bridge, line_distance, tags

TALL = 1.8          # 人の高さ
STEP = 1.01         # 1歩で上り下りできる高さ（ジャンプで1マス）
AROUND = 16         # 端からこのマス数の中だけを歩いて調べる
HIGH = 2.5          # 地面からこれより高い床を「橋の床」とみなす


class Walk:
    """get(x, y, z) → ブロックの状態。立てる床の高さと、歩いて行ける所を返す"""

    def __init__(self, get, y0, y1):
        self.get, self.y0, self.y1 = get, y0, y1
        self.top, self.cols, self.low = {}, {}, {}

    def height(self, state):
        """そのブロックの上の面の高さ（通り抜けられる物は 0）"""
        if state not in self.top:
            n = state.split("[")[0].split("{")[0].replace("minecraft:", "")
            if n.endswith(("_door", "_fence_gate", "_button", "_carpet", "ladder", "_pressure_plate", "_sign", "torch", "rail")):
                h = 0.0
            else:
                h = max((b[4] for b in block_boxes(state) or () if b[3] > b[0]), default=0.0)
                h = 1.5 if h and n.endswith(("_fence", "_wall")) else h
            self.top[state] = h
        return self.top[state]

    def floors(self, x, z):
        if (x, z) not in self.cols:
            hs = [self.height(self.get(x, y, z)) for y in range(self.y0, self.y1 + 1)]
            out = []
            for i, h in enumerate(hs):
                # 上に体が入る空きがあり、下から突き出た柵などに埋まっていない
                if h and h <= 1 and not (i and hs[i - 1] > 1) and all(
                        not hs[k] for k in range(i + 1, min(len(hs), i + 1 + math.ceil(TALL - (1 - h))))):
                    out.append(self.y0 + i + h)
            self.cols[(x, z)] = out
        return self.cols[(x, z)]

    def ground(self, x, z):
        """まわりの地面の高さ（近くの列の、いちばん低い床で一番多い高さ）"""
        k = (x // 8, z // 8)
        if k not in self.low:
            cx, cz = k[0] * 8 + 4, k[1] * 8 + 4
            low = Counter(f[0] for a in range(-15, 16, 3) for b in range(-15, 16, 3) if (f := self.floors(cx + a, cz + b)))
            self.low[k] = low.most_common(1)[0][0] if low else self.y0
        return self.low[k]

    def reach(self, starts, inside):
        seen, todo = set(starts), deque(starts)
        while todo:
            x, z, h = todo.popleft()
            for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                for g in self.floors(a, b) if inside(a, b) else ():
                    if abs(g - h) <= STEP and (a, b, g) not in seen:
                        seen.add((a, b, g))
                        todo.append((a, b, g))
        return seen


def bridges(area, center, radius):
    """範囲の中の、人が歩く橋。[(way, 頂点の列)]"""
    out = []
    for i, w in area.geo.ways.items():
        if is_bridge(tags(w)) and tags(w)["highway"] in WALK and area.complete(w) and len(w["nodes"]) > 1:
            line = [area.xz(n) for n in w["nodes"]]
            if line_distance(center, line) <= radius and any(in_world(area, p) for p in along(line)):
                out.append((i, line))
    return out


def cells_near(geo, cells, reach=6, half=4):
    """cells から reach マス以内を通る橋の、床と手すりのマス（橋の線から half マスまで）"""
    area, out = Area(geo), set()
    xs, zs = [x for x, _ in cells], [z for _, z in cells]
    x0, x1, z0, z1 = min(xs) - reach, max(xs) + reach, min(zs) - reach, max(zs) + reach
    for i, w in geo.ways.items():
        if is_bridge(tags(w)) and tags(w)["highway"] in WALK and area.complete(w):
            for x, z in along([area.xz(n) for n in w["nodes"]], 1.0):
                if x0 <= x <= x1 and z0 <= z <= z1:
                    out |= {(int(x) + a, int(z) + b) for a in range(-half, half + 1) for b in range(-half, half + 1)}
    return out


def in_world(area, p):
    return 0 <= p[0] < area.bounds[0] and 0 <= p[1] < area.bounds[1]


def goals(area, way, node, line):
    """端がつながる相手ごとの (名前, そのマスが相手の中かを返す関数, 高い所で着くか)"""
    end = area.xz(node)
    stairs = tags(area.geo.ways[way])["highway"] == "steps"
    back = min((p for p in along(line) if math.dist(p, end) >= 4), key=lambda p: math.dist(p, end), default=line[0])
    far = math.dist(end, back) or 1.0
    out_x, out_z = (end[0] - back[0]) / far, (end[1] - back[1]) / far

    def beyond(x, z):
        """橋の端より先。橋の自分の床を「建物の中」と数えないため（橋が建物の壁ぎわを通ることがある）"""
        return (x - end[0]) * out_x + (z - end[1]) * out_z >= 2 or line_distance((x, z), line) >= 7

    out = []
    for i in sorted(area.at[node] - {way}):
        t = tags(area.geo.ways[i])
        if "highway" in t and area.complete(area.geo.ways[i]):
            other = [area.xz(n) for n in area.geo.ways[i]["nodes"]]
            kind = "橋" if is_bridge(t) else "階段" if t["highway"] == "steps" else "道"
            out.append((f"{kind} {i}", lambda x, z, other=other: math.dist((x + .5, z + .5), end) >= 3.5
                        and line_distance((x + .5, z + .5), other) <= 1.5, kind == "橋"))
    for i, poly in area.solid.items():
        t = tags(area.geo.ways[i])
        if t.get("building") != "roof" and edge_distance(end, poly) <= NEAR:
            out.append((f"建物 {t.get('name') or i}", lambda x, z, poly=poly: beyond(x + .5, z + .5)
                        and point_in_polygon(x + .5, z + .5, poly), not stairs))
    if tags(area.geo.nodes[node]).get("highway") == "elevator":
        out = [g for g in out if not g[0].startswith("道")]      # 下の道へは、エレベーターで下りる
        out.append(("エレベーター", lambda x, z: math.dist((x + .5, z + .5), end) <= 1.5, True))
    return out


def deck_floor(walk, x, z):
    """その場所の橋の床（いちばん低い、下の地面より高い床。屋根の上は選ばない）"""
    ground = walk.ground(x, z)
    return next((h for h in walk.floors(x, z) if h > ground + HIGH), None)


def along(line, step=2.0):
    for a, b in zip(line, line[1:]):
        n = max(1, round(math.dist(a, b) / step))
        for k in range(n):
            yield a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n
    yield line[-1]


def look(area, walk, way, line):
    """橋の床のマスと、結果 [(場所, 文, よいか)]。端のほか、橋の途中で床が切れている所も挙げる"""
    points = [(int(x), int(z)) for x, z in along(line) if in_world(area, (x, z))]
    deck = {p: h for p in points if (h := deck_floor(walk, *p)) is not None}
    out = []
    if not deck:
        return deck, [(points[len(points) // 2], "高い所に橋の床が無い", False)]
    on = [k for k, p in enumerate(points) if p in deck]
    holes = [points[k] for k in range(on[0], on[-1]) if points[k] not in deck]
    if holes:
        out.append((holes[0], f"橋の途中で床が切れている（{len(holes)} か所）", False))
    nodes = area.geo.ways[way]["nodes"]
    for node in dict.fromkeys((nodes[0], nodes[-1])):
        end = area.xz(node)
        at = tuple(map(round, end))
        if not in_world(area, end):
            out.append((at, "ワールドの外", True))
            continue
        inside = lambda x, z: math.dist((x + .5, z + .5), end) <= AROUND
        starts = [(*p, h) for p, h in deck.items() if inside(*p)]
        if not starts:
            out.append((at, "端の近くに橋の床が無い", False))
            continue
        ground = walk.ground(*map(int, end))
        cells = walk.reach(starts, inside)
        want = goals(area, way, node, line)
        got = [n for n, ok, high in want if any((h > ground + HIGH or not high) and ok(x, z) for x, z, h in cells)]
        if not want:
            got = ["地面"] if any(h <= ground + 1 for _, _, h in cells) else []
            want = [("相手が OSM に無い（写真で確かめる）",)]
        out.append((at, "届く: " + "、".join(got) if got else "届かない: " + "、".join(w[0] for w in want), bool(got)))
    return deck, out


def before_after(geo, before, after, site, y0, y1):
    """施工の前後を比べ、橋についての警告を返す。before・after は get(x, y, z)。
    site は施工するマス。橋の床が消える所と、施工の後に届かない端（site のそば）を挙げる"""
    area = Area(geo)
    cx, cz = sum(x for x, _ in site) / len(site), sum(z for _, z in site) / len(site)
    size = max(math.dist((cx, cz), c) for c in site)
    was, now = Walk(before, y0, y1), Walk(after, y0, y1)
    warns = []
    for way, line in bridges(area, (cx, cz), size + 6):
        old, _ = look(area, was, way, line)
        deck, ends = look(area, now, way, line)
        lost = sorted(p for p in old if p not in deck)
        if lost:
            warns.append(f"消える橋: 橋 {way} の床が、施工で {len(lost)} か所なくなる（例 {lost[:3]}）。"
                         "橋も部品として作り直し、両端を相手の床までつなぐ"
                         "（橋に触らないなら site_cells から bridge_ends.cells_near(geo, roof) を引いて残す）")
        for at, text, ok in ends:
            if not ok and any(math.dist(at, c) <= 8 for c in site):
                warns.append(f"つながらない橋: 橋 {way} の {at} が「{text}」。"
                             "床を相手まで延ばし、つなぎ目の壁・手すり・植え込みに橋の幅の口を開ける")
    return warns


def main(argv):
    osm = None
    if "--osm" in argv:
        k = argv.index("--osm")
        osm = Path(argv[k + 1])
        del argv[k:k + 2]
    if not argv:
        sys.exit(__doc__)
    from world_reader import load_area
    geo = OsmGeometry(osm)
    area = Area(geo)
    if "," in argv[0]:
        center = tuple(map(float, argv[0].split(",")))
    else:
        c = geo.cells(int(argv[0]))
        center = sum(x for x, _ in c) / len(c), sum(z for _, z in c) / len(c)
    radius = float(argv[1]) if len(argv) > 1 else 60
    found = bridges(area, center, radius)
    pts = [p for _, line in found for p in line] + [center]
    pad, (w, d) = AROUND + 2, area.bounds
    snap = load_area(max(0, int(min(x for x, _ in pts)) - pad), max(0, int(min(z for _, z in pts)) - pad),
                     min(int(w), int(max(x for x, _ in pts)) + pad), min(int(d), int(max(z for _, z in pts)) + pad))
    sys.exit(1 if show(area, Walk(snap.get, snap.bounds[1], snap.bounds[4]), found) else 0)


def show(area, walk, found):
    """一覧を出し、届かない端の数を返す"""
    bad = 0
    for way, line in found:
        _, ends = look(area, walk, way, line)
        print(f"- 橋 {way}")
        for at, text, ok in ends:
            bad += not ok
            print(f"    {'○' if ok else '×'} {at[0]},{at[1]}: {text}")
    print(f"橋 {len(found)} 本、つながっていない所 {bad} か所")
    return bad


if __name__ == "__main__":
    main(sys.argv[1:])
