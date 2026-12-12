#!/usr/bin/env python3
"""Pemindai rahasia dan berkas kunci (SEC-39, hardening-release N01/N05).

Pakai: scan_secrets.py [ROOT]   (bawaan: akar repo; keluar 1 bila ada temuan, path berkas dicetak)

Dua pemeriksaan:
  1. Nama berkas terlarang di pohon kerja (keystore, profil provisioning, konfigurasi Firebase, key.properties),
     termasuk yang diabaikan .gitignore: di CI hasil checkout hanya berisi berkas terlacak.
  2. Isi berkas teks yang cocok pola rahasia (kunci privat, token penyedia, kredensial literal).
Baris yang sengaja dibiarkan (nilai uji publik) diberi penanda `secret-scan:allow` di baris yang sama.
"""
import os
import re
import sys

SKIP_DIRS = {".git", "node_modules", "target", "build", ".dart_tool", ".svelte-kit", ".gradle", "playwright-report", "test-results", ".idea"}
FORBIDDEN_NAMES = re.compile(r"(\.jks|\.keystore|\.p12|\.pfx|\.mobileprovision|\.p8)$|^(key\.properties|google-services\.json|GoogleService-Info\.plist)$")
MAX_BYTES = 2_000_000

PATTERNS = [
    ("kunci privat", re.compile(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP |ENCRYPTED )?PRIVATE KEY")),
    ("kunci akses AWS", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("token GitHub", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{36,}\b")),
    ("token Slack", re.compile(r"\bxox[abprs]-[A-Za-z0-9-]{10,}")),
    ("kunci API Google", re.compile(r"\bAIza[0-9A-Za-z_\-]{35}\b")),
    ("JWT literal", re.compile(r"\beyJ[A-Za-z0-9_\-]{10,}\.eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}")),
    (
        "kredensial literal",
        re.compile(r"""(?i)\b(?:secret|passwd|password|api[_-]?key|access[_-]?token|private[_-]?key)\b["']?\s*[:=]\s*["'][A-Za-z0-9/+_\-]{24,}["']"""),
    ),
]


def is_text(path: str) -> bool:
    try:
        with open(path, "rb") as f:
            chunk = f.read(4096)
    except OSError:
        return False
    return b"\0" not in chunk


def scan(root: str) -> list[str]:
    found: list[str] = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for name in filenames:
            path = os.path.join(dirpath, name)
            rel = os.path.relpath(path, root)
            if FORBIDDEN_NAMES.search(name):
                found.append(f"{rel}: berkas kunci/rahasia tidak boleh ada di repo")
                continue
            try:
                if os.path.getsize(path) > MAX_BYTES or not is_text(path):
                    continue
                with open(path, encoding="utf-8", errors="ignore") as f:
                    for no, line in enumerate(f, 1):
                        if "secret-scan:allow" in line:
                            continue
                        for label, rx in PATTERNS:
                            if rx.search(line):
                                found.append(f"{rel}:{no}: dugaan {label}")
                                break
            except OSError:
                continue
    return found


def main() -> int:
    root = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    found = scan(os.path.abspath(root))
    for line in found:
        print(f"FAIL {line}")
    if found:
        print(f"scan-secrets: {len(found)} temuan")
        return 1
    print("scan-secrets: OK (tanpa rahasia atau berkas kunci)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
