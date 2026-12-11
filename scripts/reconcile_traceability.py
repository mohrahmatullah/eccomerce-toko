#!/usr/bin/env python3
"""Rekonsiliasi status openspec/frd-traceability.md terhadap bukti nyata di repo.

Bukti per skenario `<change>-<ID>`: nama lengkap di e2e/tests, .maestro, scripts/checks, backend/tests, web/src, tes Flutter;
atau judul tes `'<ID> ...'` / berkas `<ID>*.spec.ts` di e2e/tests/<change>/. Baris yang sudah bertanda done/implemented/deferred
tidak diubah (kecuali --force). Hasil: done | partial (id tanpa bukti) | tetap planned bila tidak ada skenario sama sekali.
Pemakaian: reconcile_traceability.py [--write] [--force-change CHANGE]
"""
import os, re, sys, glob

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
os.chdir(ROOT)
EXT = (".ts", ".rs", ".yaml", ".yml", ".dart", ".sh", ".mjs")
DIRS = ["e2e/tests", ".maestro", "scripts/checks", "backend/tests", "backend/crates", "web/src", "mobile-buyer/test", "mobile-seller/test"]
cache_files: dict[str, str] = {}


def corpus():
    if cache_files:
        return cache_files
    for d in DIRS:
        for root, _, fs in os.walk(d):
            for f in fs:
                if f.endswith(EXT):
                    p = os.path.join(root, f)
                    try:
                        cache_files[p] = open(p, errors="ignore").read()
                    except OSError:
                        pass
    return cache_files


# Skenario yang butuh emulator/perangkat: skrip atau flow ada/ditulis, tetapi belum dijalankan (TODO(verify)).
UNVERIFIED = {"hardening-release-C07", "hardening-release-C21", "hardening-release-C18", "hardening-release-C11", "hardening-release-N04"}


def evidence(change: str, sid: str) -> list[str]:
    full = f"{change}-{sid}"
    if full in UNVERIFIED:
        return []
    pat = re.compile(re.escape(full) + r"(?![\w])")
    hits = [p for p, t in corpus().items() if pat.search(t) or pat.search(p)]
    if hits:
        return hits
    short = re.compile(r"""(?:test(?:\.\w+)?|it)\(\s*['"`]""" + sid + r"\b")
    hits = [p for p, t in corpus().items() if p.startswith(f"e2e/tests/{change}/") and short.search(t)]
    hits += glob.glob(f"e2e/tests/{change}/{sid}*.spec.ts")
    return hits


def scenario_ids(change: str, cell: str) -> list[tuple[str, str]]:
    ids, cur = [], change
    for tok in re.split(r"[,;]", cell):
        tok = tok.strip()
        m = re.match(r"^(.*)-([CNEM]\d\d)$", tok)
        if m:
            cur = m.group(1)
            ids.append((cur, m.group(2)))
        elif re.match(r"^[CNEM]\d\d$", tok):
            ids.append((cur, tok))
    return ids


def main() -> int:
    write = "--write" in sys.argv
    forced = sys.argv[sys.argv.index("--force-change") + 1] if "--force-change" in sys.argv else None
    out, counts = [], {}
    for line in open("openspec/frd-traceability.md", encoding="utf-8").read().split("\n"):
        c = [x.strip() for x in line.strip().strip("|").split("|")] if line.startswith("| ") else []
        if len(c) != 8 or c[0] == "FRD id" or set(c[0]) <= set("-"):
            out.append(line)
            continue
        change, old = c[2], c[7]
        ids = scenario_ids(change, c[4])
        keep = re.match(r"(done|implemented|deferred)", old) and change != forced
        if keep or not ids:
            counts[old.split(" ")[0]] = counts.get(old.split(" ")[0], 0) + 1
            out.append(line)
            continue
        missing = [f"{ch}-{s}" for ch, s in ids if not evidence(ch, s)]
        deferred_note = re.search(r"\((.*)\)", old) if old.startswith("planned (") else None
        if deferred_note and "deferred" in deferred_note.group(1):
            new = f"deferred ({deferred_note.group(1)})"
        elif missing:
            new = f"partial (tanpa bukti bernama, cek berbasis nama; lihat dod.md change: {', '.join(m.split('-', 1)[0] and m for m in missing)})"
        else:
            new = "done (belum deploy)"
        c[7] = new
        counts[new.split(" ")[0]] = counts.get(new.split(" ")[0], 0) + 1
        out.append("| " + " | ".join(c) + " |")
    print(counts)
    if write:
        open("openspec/frd-traceability.md", "w", encoding="utf-8").write("\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
