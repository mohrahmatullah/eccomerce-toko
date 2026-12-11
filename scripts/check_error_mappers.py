#!/usr/bin/env python3
"""Setiap kode di openapi/error_codes.json harus punya entri pesan di mapper Dart (kedua APK) dan TS (DOD-07).

Pakai: check_error_mappers.py [ROOT]. Keluar 1 dan menyebut kode yang hilang per berkas.
"""
import json
import os
import re
import sys

FILES = [
    "mobile-buyer/lib/core/network/error_messages.dart",
    "mobile-seller/lib/core/network/error_messages.dart",
    "web/src/lib/api/error-messages.ts",
]


def main() -> int:
    root = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    codes = [r["code"] for r in json.load(open(os.path.join(root, "openapi", "error_codes.json"), encoding="utf-8"))]
    bad = 0
    for rel in FILES:
        text = open(os.path.join(root, rel), encoding="utf-8").read()
        for code in codes:
            if not re.search(r"""["']""" + re.escape(code) + r"""["']\s*:\s*["']""", text):
                print(f"FAIL {rel}: kode {code} tidak punya pesan")
                bad = 1
    if not bad:
        print(f"check-error-mappers: OK ({len(codes)} kode x {len(FILES)} berkas)")
    return bad


if __name__ == "__main__":
    sys.exit(main())
