#!/usr/bin/env python3
"""Hasilkan e2e/fixtures/frd-routes.json dari tabel FRD §6.3-6.9 (DOD-01).

Setiap entri: {"section", "methods": [...], "path"}. Pemeriksaan C03 mensyaratkan path ada di /openapi.json dengan
salah satu method yang tercantum (sel FRD memuat singkatan "GET/DELETE" untuk path berbeda, jadi cocok per-path).
Pemakaian: gen_frd_routes.py [--check]
"""
import json
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT = os.path.join(ROOT, "e2e", "fixtures", "frd-routes.json")
SECTIONS = ("6.3", "6.4", "6.5", "6.6", "6.7", "6.8", "6.9")
METHODS = r"(?:GET|POST|PUT|PATCH|DELETE)(?:/(?:GET|POST|PUT|PATCH|DELETE))*"
# Singkatan "· /register · /login" pada baris auth penjual diperluas eksplisit.
SELLER_AUTH = ["otp/request", "register", "login", "refresh", "logout", "password/reset"]


def split_methods(cell: str) -> list[str]:
    return [m for m in re.split(r"/", cell.strip()) if m]


def parse() -> list[dict]:
    lines = open(os.path.join(ROOT, "FRD.md"), encoding="utf-8").read().split("\n")
    out, section = [], None
    for line in lines:
        m = re.match(r"^## (6\.\d+)\b", line)
        if m:
            section = m.group(1) if m.group(1) in SECTIONS else None
            continue
        if line.startswith("# ") and not line.startswith("# 6."):
            section = None
        if not section or not line.startswith("|") or set(line.replace("|", "").strip()) <= set("-: "):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if cells[0] in ("Method", "Path"):
            continue
        if section == "6.9":
            method_cell, path_cell = (re.match(r"`(\w+) ", cells[0]).group(1), cells[0]) if cells[0].startswith("`") else (None, None)
            if method_cell:
                out.append({"section": section, "methods": [method_cell], "path": re.search(r"`\w+ (/[^`]+)`", cells[0]).group(1)})
            continue
        if not re.fullmatch(METHODS, cells[0]):
            continue
        default_methods = split_methods(cells[0])
        path_cell = cells[1]
        if "/auth/seller/otp/request" in path_cell:
            for suffix in SELLER_AUTH:
                out.append({"section": section, "methods": default_methods, "path": f"/auth/seller/{suffix}"})
            continue
        previous = None
        for seg in path_cell.split("·"):
            inline = re.match(rf"\s*({METHODS})\s+`(/[^`]+)`", seg)
            if inline:
                out.append({"section": section, "methods": split_methods(inline.group(1)), "path": inline.group(2)})
                previous = inline.group(2)
                continue
            for p in re.findall(r"`(/[^`]+)`", seg):
                # Singkatan relatif ("· /reject"): satu segmen menggantikan segmen terakhir path sebelumnya.
                if previous and p.count("/") == 1:
                    p = previous.rsplit("/", 1)[0] + p
                out.append({"section": section, "methods": default_methods, "path": p})
                previous = p
    # path "(web)" seperti /o/{short_code} dilayani web, bukan API
    return [r for r in out if not r["path"].startswith("/o/")]


def main() -> int:
    routes = parse()
    text = json.dumps(routes, indent=1, ensure_ascii=False) + "\n"
    if "--check" in sys.argv:
        have = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if have != text:
            print("FAIL e2e/fixtures/frd-routes.json tidak sama dengan hasil generate")
            return 1
        print(f"frd-routes: OK ({len(routes)} rute)")
        return 0
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"tulis {os.path.relpath(OUT, ROOT)} ({len(routes)} rute)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
