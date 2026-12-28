"""
arnis が自動で作っただけの物（まだ写真から作り直していない建物・屋根・橋・エレベーター）を一覧にする。
ウェブで写真を探す前に使う（references/photo_search.md）。読むだけで、ワールドには何も書かない。

使い方: python unbuilt.py <way番号 か x,z> [半径=60] [--built 番号,番号] [--osm OSMのJSON]
  - 作り直した建物は、作業フォルダの designs/ の WAY から読んで外す。ほかに外す物は --built に書く
  - 橋は、両端が何につながるかも出す。つながる相手は写真でも確かめる
"""

import math
import re
import sys
from pathlib import Path

import config
from parcel import OsmGeometry, point_in_polygon

NEAR = 3        # 端がこのマス数以内なら、その建物につながるとみなす
WALK = {"footway", "path", "pedestrian", "steps", "corridor", "cycleway"}


def tags(e):
    return e.get("tags") or {}


def is_bridge(t):
    return t.get("bridge", "no") != "no" and "highway" in t and t.get("area") != "yes"


def edge_distance(p, poly):
    """点から建物の輪郭までの距離。中にあれば 0。"""
    return 0.0 if point_in_polygon(*p, poly) else line_distance(p, poly + poly[:1])


def line_distance(p, line):
    best = math.inf
    for (ax, az), (bx, bz) in zip(line, line[1:]):
        n = (bx - ax) ** 2 + (bz - az) ** 2
        k = 0 if n == 0 else max(0, min(1, ((p[0] - ax) * (bx - ax) + (p[1] - az) * (bz - az)) / n))
        best = min(best, math.dist(p, (ax + k * (bx - ax), az + k * (bz - az))))
    return best


class Area:
    def __init__(self, geo):
        self.geo = geo
        self.at = {}                                         # 点 → その点を使う way
        for i, w in geo.ways.items():
            for n in w["nodes"]:
                self.at.setdefault(n, set()).add(i)
        self.bounds = geo.m["scale_factor_x"], geo.m["scale_factor_z"]
        self.solid = {i: geo.polygon(i) for i, w in geo.ways.items()
                      if ("building" in tags(w) or "building:part" in tags(w)) and self.complete(w) and len(w["nodes"]) > 3}
        self.named = [(tags(geo.ways[i])["name"], p) for i, p in self.solid.items() if "name" in tags(geo.ways[i])]

    def complete(self, w):
        return all(n in self.geo.nodes for n in w["nodes"])

    def xz(self, node):
        e = self.geo.nodes[node]
        return self.geo.to_mc(e["lat"], e["lon"])

    def name_near(self, p, limit=30):
        """いちばん近い、名前のある建物（無ければ空）"""
        d, name = min(((edge_distance(p, poly), name) for name, poly in self.named), default=(math.inf, ""))
        return [name] if d <= limit else []

    def through(self, line):
        """橋が通り抜ける、名前のある建物"""
        walk = [(a[0] + (b[0] - a[0]) * k / 8, a[1] + (b[1] - a[1]) * k / 8) for a, b in zip(line, line[1:]) for k in range(1, 8)]
        return [name for name, poly in self.named if any(point_in_polygon(*p, poly) for p in walk)]

    def end_of(self, way, node):
        """橋の端が何につながるか"""
        x, z = p = self.xz(node)
        if not (0 <= x < self.bounds[0] and 0 <= z < self.bounds[1]):
            return "ワールドの外"
        out = []
        for i in sorted(self.at[node] - {way}):
            t, nodes = tags(self.geo.ways[i]), self.geo.ways[i]["nodes"]
            if is_bridge(t):
                out.append(f"橋 {i} の" + ("端" if node in (nodes[0], nodes[-1]) else "途中"))
            elif t.get("highway") == "steps":
                out.append("階段")
            elif "highway" in t:
                out.append("道")
        if tags(self.geo.nodes[node]).get("highway") == "elevator":
            out.append("エレベーター")
        hits = [tags(self.geo.ways[i]) | {"id": i} for i, poly in self.solid.items() if edge_distance(p, poly) <= NEAR]
        hits.sort(key=lambda t: ("name" not in t, t.get("building") == "roof"))
        out += [("屋根 " if t.get("building") == "roof" else "建物 ") + str(t.get("name") or t["id"]) for t in hits[:2]]
        return "、".join(dict.fromkeys(out)) or "OSM に相手が無い（写真で確かめる）"


def designed():
    """作業フォルダの設計が作り直した建物の番号"""
    root = config.work("designs")
    return {int(m) for f in root.rglob("*.py") for m in re.findall(r"^WAY\s*=\s*(\d+)", f.read_text(encoding="utf-8"), re.M)} \
        if root.exists() else set()


def kind_of(t):
    if is_bridge(t):
        return "橋の階段" if t["highway"] == "steps" else "橋" if t["highway"] in WALK else "橋（車道）"
    if t.get("building") == "roof":
        return "屋根"
    return "建物" if "building" in t else None


WORDS = {"橋": "歩行者デッキ 連絡通路 外観", "橋の階段": "歩行者デッキ 階段 外観", "橋（車道）": "高架 道路橋 外観", "屋根": "屋根 広場 外観", "建物": "外観"}


def rows(area, center, radius, skip):
    for i, w in area.geo.ways.items():
        t = tags(w)
        kind = kind_of(t)
        if not kind or i in skip or not area.complete(w):
            continue
        pts = [area.xz(n) for n in w["nodes"]]
        gap = line_distance(center, pts)
        inside = any(0 <= x < area.bounds[0] and 0 <= z < area.bounds[1] for x, z in pts)
        if gap > radius or not inside:
            continue
        xs, zs = [p[0] for p in pts], [p[1] for p in pts]
        ends = [(tuple(map(round, area.xz(n))), area.end_of(i, n)) for n in (w["nodes"][0], w["nodes"][-1])] if is_bridge(t) else []
        through = area.through(pts) if ends else []
        near = area.name_near(pts[0]) + through + area.name_near(pts[-1]) if ends else area.name_near(((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2))
        names = list(dict.fromkeys(([t["name"]] if "name" in t else []) + near))
        yield gap, kind, i, t.get("name", ""), (round(min(xs)), round(max(xs)), round(min(zs)), round(max(zs))), ends, through, \
            " ".join(names + [WORDS[kind]]) if names else "名前が無い（まわりの店名・住所とストリートビューで探す）"


def main(argv):
    opt = {"--built": "", "--osm": ""}
    for k in opt:
        if k in argv:
            at = argv.index(k)
            opt[k] = argv[at + 1]
            del argv[at:at + 2]
    if not argv:
        sys.exit(__doc__)
    geo = OsmGeometry(Path(opt["--osm"]) if opt["--osm"] else None)
    if "," in argv[0]:
        center = tuple(map(float, argv[0].split(",")))
    else:
        c = geo.cells(int(argv[0]))
        center = sum(x for x, _ in c) / len(c), sum(z for _, z in c) / len(c)
    radius = float(argv[1]) if len(argv) > 1 else 60
    skip = designed() | {int(v) for v in opt["--built"].split(",") if v}
    found = sorted(rows(Area(geo), center, radius, skip), key=lambda r: (not r[1].startswith("橋"), r[0]))
    print(f"arnis が作っただけの物: {len(found)}（中心 {center[0]:.0f},{center[1]:.0f} から {radius:.0f} マス。橋を先、近い順）。検索の言葉には地名を足す")
    for gap, kind, i, name, (x0, x1, z0, z1), ends, through, query in found:
        print(f"- {kind} {i} {name} X{x0}〜{x1} Z{z0}〜{z1}")
        for p, what in ends:
            print(f"    端 {p[0]},{p[1]}: {what}")
        if through:
            print(f"    通り抜ける建物: {'、'.join(dict.fromkeys(through))}")
        print(f"    検索: {query}")


if __name__ == "__main__":
    main(sys.argv[1:])
