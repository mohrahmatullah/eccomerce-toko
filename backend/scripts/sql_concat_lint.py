#!/usr/bin/env python3
"""Lint CI `sql-concat-lint` (FRD SEC-31): SQL hanya terparametrisasi.

Gagal (exit 1, `file:baris: pesan`) bila kode produksi (`crates/*/src/**/*.rs`):
  1. memakai `format!`/`concat!` yang berisi SQL (SELECT..FROM, INSERT INTO, UPDATE..SET, DELETE FROM) dan placeholder `{`;
  2. menyambung literal SQL dengan `+`;
  3. memakai `AssertSqlSafe` (membungkus SQL dinamis agar lolos pemeriksaan sqlx).
`backend/tests/` (fixture tes) dikecualikan. Pengecualian satu baris: komentar `// sql-lint: allow`.
Pemakaian: sql_concat_lint.py [<direktori backend>]
"""
import re
import sys
from pathlib import Path

SQL = re.compile(
    r"\b(select\b.+\bfrom\b|insert\s+into\b|update\s+[\w\".]+\s+set\b|delete\s+from\b)", re.I | re.S
)
FORMAT_CALL = re.compile(r"\b(format|concat)!\s*\(")
CONCAT = re.compile(r"\"[^\"]*\b(select|insert|update|delete)\b[^\"]*\"\s*(\.to_owned\(\)|\.to_string\(\))?\s*\+", re.I)
ALLOW = "sql-lint: allow"


def call_text(lines, start):
    """Teks pemanggilan makro sejak baris `start` sampai kurung tutup seimbang (maks 25 baris)."""
    depth, buf = 0, []
    for i in range(start, min(start + 25, len(lines))):
        for ch in lines[i]:
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
        buf.append(lines[i])
        if depth <= 0 and "(" in "".join(buf):
            break
    return "\n".join(buf)


def scan(path):
    problems = []
    lines = path.read_text(encoding="utf-8").splitlines()
    for i, line in enumerate(lines):
        if ALLOW in line or line.lstrip().startswith("//"):
            continue
        m = FORMAT_CALL.search(line)
        if m:
            text = call_text(lines, i)
            if SQL.search(text) and "{" in text.split("!", 1)[1]:
                problems.append((i + 1, "SQL dibangun dengan format!/concat! (gunakan bind parameter)"))
        if CONCAT.search(line):
            problems.append((i + 1, "SQL disambung dengan '+' (gunakan bind parameter)"))
        if "AssertSqlSafe" in line:
            problems.append((i + 1, "AssertSqlSafe dilarang di kode produksi (hanya fixture di backend/tests/)"))
    return problems


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    failed = False
    for path in sorted(root.glob("crates/*/src/**/*.rs")):
        for line_no, msg in scan(path):
            print(f"{path}:{line_no}: {msg}")
            failed = True
    if failed:
        print("sql-concat-lint GAGAL", file=sys.stderr)
        return 1
    print("sql-concat-lint OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
