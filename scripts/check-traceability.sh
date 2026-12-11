#!/usr/bin/env bash
# DOD-09: setiap id FRD di openspec/frd-traceability.md berstatus done/implemented/deferred/partial dengan alasan; tidak ada 'planned'.
# `partial` dan `deferred` wajib memuat alasan dalam kurung. Pemakaian: check-traceability.sh [FILE]
set -euo pipefail
f="${1:-$(cd "$(dirname "$0")/.." && pwd)/openspec/frd-traceability.md}"
python3 - "$f" <<'PY'
import re, sys
bad, rows, derived = [], 0, 0
text = open(sys.argv[1], encoding="utf-8").read()
for n, line in enumerate(text.split("\n"), 1):
    if not line.startswith("| "):
        continue
    c = [x.strip() for x in line.strip().strip("|").split("|")]
    if len(c) == 8 and c[0] not in ("FRD id",) and not set(c[0]) <= set("-"):
        rows += 1
        st = c[7]
        if not re.match(r"^(done|implemented)\b", st) and not re.match(r"^(deferred|partial) \(.+\)", st):
            bad.append(f"baris {n}: {c[0]} status '{st}'")
        if (not c[4] or c[4] == "-") and not st.startswith("deferred"):
            bad.append(f"baris {n}: {c[0]} tanpa skenario")
    elif len(c) == 4:
        derived += 1
        if "[DERIVED]" not in c[3] and c[0] not in ("Item", "---"):
            pass
if rows < 150:
    bad.append(f"hanya {rows} baris FRD ditemukan")
for b in bad:
    print("FAIL", b, file=sys.stderr)
if bad:
    sys.exit(1)
print(f"traceability OK: {rows} baris FRD bersatus done/implemented/partial/deferred (tanpa 'planned')")
PY
