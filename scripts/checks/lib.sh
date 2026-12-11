# Fungsi bersama skrip pemeriksaan hardening-release. Di-source, bukan dijalankan.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
export DATABASE_URL="${DATABASE_URL:-postgres://daridanke:daridanke@localhost:5433/daridanke}"
export REDIS_URL="${REDIS_URL:-redis://localhost:6379}"
PG_ADMIN_URL="${PG_ADMIN_URL:-${DATABASE_URL%/*}/postgres}"
ok() { echo "OK: $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
# Berhenti dengan kode 77 (SKIP) bila prasyarat lingkungan tidak ada; CI memperlakukan 77 sebagai gagal (CI_STRICT=1).
skip() { echo "SKIP: $*" >&2; [ "${CI_STRICT:-0}" = 1 ] && exit 1; exit 77; }
# Pastikan sebuah perintah gagal (untuk skenario negatif).
expect_fail() { local out; out="$(mktemp)"; if "$@" >"$out" 2>&1; then cat "$out"; rm -f "$out"; return 1; else cat "$out" >&2; rm -f "$out"; return 0; fi; }
