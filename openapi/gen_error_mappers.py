#!/usr/bin/env python3
"""Hasilkan tabel kode galat -> pesan id-ID untuk klien dari openapi/error_codes.json (DOD-07).

  python3 openapi/gen_error_mappers.py            # tulis berkas
  python3 openapi/gen_error_mappers.py --check    # gagal bila berkas tidak sama dengan hasil generate

Sumber: `cargo run -p api -- error-codes > openapi/error_codes.json`. Berkas keluaran tidak boleh disunting tangan.
"""
import json
import os
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
TARGETS = {
    "mobile-buyer/lib/core/network/error_messages.dart": "dart",
    "mobile-seller/lib/core/network/error_messages.dart": "dart",
    "web/src/lib/api/error-messages.ts": "ts",
}
HEADER = "GENERATED oleh openapi/gen_error_mappers.py dari openapi/error_codes.json. Jangan disunting tangan."


def dart_str(s: str) -> str:
    return "'" + s.replace("\\", "\\\\").replace("'", "\\'").replace("$", "\\$") + "'"


def render(kind: str, rows: list[dict]) -> str:
    if kind == "dart":
        body = "\n".join(f"  {dart_str(r['code'])}: {dart_str(r['message'])}," for r in rows)
        return (
            f"// {HEADER}\n\n"
            "const Map<String, String> errorMessages = {\n" + body + "\n};\n\n"
            "const fallbackErrorMessage = 'Terjadi kesalahan. Coba lagi.';\n\n"
            "/// Pesan id-ID untuk kode galat; kode yang tidak dikenal memakai pesan umum.\n"
            "String errorMessageFor(String code) => errorMessages[code] ?? fallbackErrorMessage;\n"
        )
    body = "\n".join(f"\t{json.dumps(r['code'])}: {json.dumps(r['message'], ensure_ascii=False)}," for r in rows)
    return (
        f"// {HEADER}\n\n"
        "export const errorMessages: Record<string, string> = {\n" + body + "\n};\n\n"
        "export const fallbackErrorMessage = 'Terjadi kesalahan. Coba lagi.';\n\n"
        "/** Pesan id-ID untuk kode galat; kode yang tidak dikenal memakai pesan umum. */\n"
        "export const errorMessageFor = (code: string): string => errorMessages[code] ?? fallbackErrorMessage;\n"
    )


def main() -> int:
    check = "--check" in sys.argv
    with open(os.path.join(ROOT, "openapi", "error_codes.json"), encoding="utf-8") as f:
        rows = json.load(f)
    bad = 0
    for rel, kind in TARGETS.items():
        path = os.path.join(ROOT, rel)
        want = render(kind, rows)
        if check:
            have = open(path, encoding="utf-8").read() if os.path.exists(path) else ""
            # `dart format` mengubah tata letak saja; bandingkan tanpa spasi/baris baru.
            squash = lambda t: "".join(t.split())
            if squash(have) != squash(want):
                print(f"FAIL {rel} tidak sama dengan hasil generate")
                bad = 1
        else:
            with open(path, "w", encoding="utf-8") as f:
                f.write(want)
            print(f"tulis {rel}")
    return bad


if __name__ == "__main__":
    sys.exit(main())
