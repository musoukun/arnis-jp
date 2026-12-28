"""
ブロックの標準の状態（向き・つながり・水など）の表 assets/block_defaults.json を作り直す。Minecraft の版を上げた時だけ使う。

26.x のワールドは、標準の値と同じ状態を保存の時に省く（下付きのハーフは "type=bottom" が無い）。
world_reader.py がこの表で埋め戻すので、設計と今のワールドを同じ書き方で比べられる。

  1. 空のフォルダで、サーバーの jar に付いている書き出しを走らせる（ワールドには触らない）:
     java -DbundlerMainClass=net.minecraft.data.Main -jar <server.jar> --reports
  2. python block_defaults.py generated/reports/blocks.json
"""

import json
import sys
from pathlib import Path

import config

TABLE = config.ASSETS / "block_defaults.json"


def main(path):
    blocks = json.loads(Path(path).read_text(encoding="utf-8"))
    out = {}
    for name, b in blocks.items():
        default = next(s for s in b["states"] if s.get("default"))
        if default.get("properties"):
            out[name] = default["properties"]
    TABLE.write_text("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(out[k])}" for k in sorted(out)) + "\n}\n", encoding="utf-8")
    print(f"{len(out)} ブロック（全 {len(blocks)}）→ {TABLE}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
