#!/usr/bin/env bash
# hardening-release-E07 (NFR-02): deploy bergulir, biner LAMA berjalan pada skema BARU.
# Bagian 1: guard statis expand/contract (+ negatif DROP COLUMN). Bagian 2 (nyata): bangun biner dari OLD_REF di
# git worktree, migrasi DB sementara dengan SEMUA migrasi saat ini, jalankan biner lama (mode all) dan lakukan
# register + login pembeli. Bawaan OLD_REF: induk commit yang menambah migrasi bernomor terbesar kedua (2 migrasi
# di belakang). E07_OLD_BIN=<path> memakai biner siap pakai (CI: biner rilis sebelumnya). E07_SKIP_REAL=1 melewati bagian 2.
source "$(dirname "$0")/lib.sh"
bash "$ROOT/scripts/check-migration-compat.sh" "${BASE_REF:-}"
work="$(mktemp -d)"
mkdir -p "$work/backend/migrations" "$work/scripts"
cp "$ROOT/scripts/check-migration-compat.sh" "$work/scripts/"
echo 'ALTER TABLE users DROP COLUMN full_name;' > "$work/backend/migrations/9999_bad.sql"
expect_fail bash "$work/scripts/check-migration-compat.sh" || fail "guard meloloskan DROP COLUMN"
rm -rf "$work"
[ "${E07_SKIP_REAL:-0}" = 1 ] && { ok "E07 guard statis saja (E07_SKIP_REAL=1)"; exit 0; }

db="hr_e07_$$"; wt=""; pid=""; log="$(mktemp)"
cleanup() {
  [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  wait 2>/dev/null || true
  [ -n "$wt" ] && git -C "$ROOT" worktree remove --force "$wt" >/dev/null 2>&1 || true
  psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS $db WITH (FORCE)" >/dev/null 2>&1 || true
  rm -f "$log"
}
trap cleanup EXIT

BIN="${E07_OLD_BIN:-}"
if [ -z "$BIN" ]; then
  new="$(ls "$ROOT/backend/migrations" | grep -E '^[0-9]{4}_' | grep -v '^9000' | sort | tail -2 | head -1)"
  add="$(git -C "$ROOT" log -1 --format=%H --diff-filter=A -- "backend/migrations/$new")"
  OLD_REF="${OLD_REF:-${add}^}"
  git -C "$ROOT" rev-parse --verify -q "$OLD_REF" >/dev/null || skip "OLD_REF $OLD_REF tidak ada (clone dangkal?)"
  wt="$(mktemp -d)/old"
  git -C "$ROOT" worktree add --detach "$wt" "$OLD_REF" >/dev/null 2>&1
  echo "membangun biner lama dari $(git -C "$ROOT" rev-parse --short "$OLD_REF") (bagian ini lambat pada build dingin)"
  (cd "$wt/backend" && SQLX_OFFLINE=true CARGO_TARGET_DIR="${E07_TARGET_DIR:-$ROOT/backend/target-old}" cargo build -q -p api)
  BIN="${E07_TARGET_DIR:-$ROOT/backend/target-old}/debug/api"
fi
[ -x "$BIN" ] || fail "biner lama tidak ada: $BIN"

psql "$PG_ADMIN_URL" -qc "CREATE DATABASE $db"
export DATABASE_URL="${PG_ADMIN_URL%/*}/$db"
sqlx migrate run --source "$ROOT/backend/migrations" >/dev/null
export APP_ENV=test PASSWORD_PEPPER=pepper-e2e-bukan-rahasia OTP_HMAC_SECRET=otp-e2e-bukan-rahasia OTP_TEST_CODE=123456
export JWT_SIGNING_KEYS="e2e-1:CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=" JWT_CURRENT_KID=e2e-1
export KEK_KEYS="1:BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU=" KEK_CURRENT=1 TRUST_PROXY=true
export CORS_ALLOWED_ORIGINS="http://localhost:5173" METRICS_BASIC_AUTH="metrics:e2e-metrics" APP_URL=https://app.daridanke.id
export S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" S3_BUCKET="${S3_BUCKET:-daridanke-media}" S3_REGION=us-east-1
export S3_ACCESS_KEY="${S3_ACCESS_KEY:-minioadmin}" S3_SECRET_KEY="${S3_SECRET_KEY:-minioadmin}"
export REDIS_URL="redis://localhost:6379/7" BIND_ADDR=127.0.0.1:18083
"$BIN" --mode all >"$log" 2>&1 & pid=$!
for _ in $(seq 1 60); do curl -sf http://127.0.0.1:18083/healthz >/dev/null && break; sleep 0.5; done
curl -sf http://127.0.0.1:18083/healthz >/dev/null || { tail -20 "$log"; fail "biner lama tidak sehat pada skema baru"; }

H=(-H 'X-App-Id: com.daridanke.buyer' -H 'X-App-Version: 1.0.0' -H "X-Device-Id: $(cat /proc/sys/kernel/random/uuid)" -H 'X-Forwarded-For: 10.7.7.7' -H 'Content-Type: application/json')
phone="08$(shuf -i 100000000-999999999 -n1)"
api=http://127.0.0.1:18083/api/v1
[ "$(curl -s -o /dev/null -w '%{http_code}' "${H[@]}" -d "{\"phone\":\"$phone\",\"purpose\":\"REGISTER\"}" $api/auth/buyer/otp/request)" = 200 ] || { tail -20 "$log"; fail "OTP pada biner lama gagal"; }
[ "$(curl -s -o /dev/null -w '%{http_code}' "${H[@]}" -d "{\"phone\":\"$phone\",\"otp_code\":\"123456\",\"full_name\":\"Uji E07\",\"password\":\"Uji-Pass-2026!\",\"accept_tos\":true}" $api/auth/buyer/register)" = 201 ] || { tail -20 "$log"; fail "register pada biner lama gagal"; }
[ "$(curl -s -o /dev/null -w '%{http_code}' "${H[@]}" -d "{\"phone\":\"$phone\",\"password\":\"Uji-Pass-2026!\"}" $api/auth/buyer/login)" = 200 ] || { tail -20 "$log"; fail "login pada biner lama gagal"; }
ok "E07 biner lama (${OLD_REF:-E07_OLD_BIN}) sehat pada skema terbaru: register + login; guard expand/contract lulus, DROP COLUMN terdeteksi"
