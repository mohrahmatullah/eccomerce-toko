#!/usr/bin/env python3
"""Membangkitkan lib/core/theme/app_tokens.dart dari tokens.css (turunan tokens.json).

Pemakaian: python3 design-system/daridanke/scripts/gen_dart_tokens.py mobile-buyer mobile-seller
Jangan mengedit app_tokens.dart dengan tangan; ubah tokens.json, regenerasi tokens.css, lalu jalankan skrip ini.
"""
import re
import sys
from pathlib import Path

CSS = Path(__file__).resolve().parents[1] / "tokens.css"


def semantic_block(css: str) -> str:
    m = re.search(r"/\* === SEMANTIC === \*/\s*:root\s*\{(.*?)\n\}", css, re.S)
    if not m:
        sys.exit("blok SEMANTIC tidak ditemukan di tokens.css")
    return m.group(1)


def camel(name: str) -> str:
    head, *rest = name.split("-")
    return head + "".join(p.capitalize() for p in rest)


def main(apps: list[str]) -> None:
    colors, others = [], []
    for name, value in re.findall(r"--([\w-]+):\s*([^;]+);", semantic_block(CSS.read_text())):
        if name.startswith("color-") and re.fullmatch(r"#[0-9A-Fa-f]{6}", value.strip()):
            colors.append((camel(name[len("color-"):]), value.strip().lstrip("#").upper()))
        elif name == "touch-min":
            others.append(("touchMin", float(value.strip().removesuffix("px"))))
    lines = [
        "// GENERATED oleh design-system/daridanke/scripts/gen_dart_tokens.py dari tokens.css. Jangan diedit.",
        "import 'dart:ui' show Color;",
        "",
        "abstract final class AppTokens {",
    ]
    lines += [f"  static const Color {n} = Color(0xFF{h});" for n, h in colors]
    lines += [f"  static const double {n} = {v};" for n, v in others]
    lines.append("}")
    out = "\n".join(lines) + "\n"
    for app in apps:
        target = Path(app) / "lib/core/theme/app_tokens.dart"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(out)
        print("tulis", target, f"({len(colors)} warna)")


if __name__ == "__main__":
    main(sys.argv[1:] or sys.exit(__doc__))
