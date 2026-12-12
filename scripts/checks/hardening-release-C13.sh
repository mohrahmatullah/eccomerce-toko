#!/usr/bin/env bash
# hardening-release-C13 (GOLIVE-01): lingkungan mirip staging disiapkan (DB termigrasi + SUPER_ADMIN + template APPROVED,
# Redis allkeys-lru + AOF everysec, env tanpa rahasia contoh) -> semua butir otomatis lulus dan daftar NEEDS-HUMAN tercetak;
# lingkungan dev apa adanya -> gagal.
source "$(dirname "$0")/lib.sh"
command -v docker >/dev/null || skip "docker tidak ada"
db="hr_c13_$$"; rname="hr-c13-redis-$$"; base="${PG_ADMIN_URL%/*}"
rname2="$rname-dev"
cleanup() { docker rm -f "$rname" "$rname2" >/dev/null 2>&1 || true; psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS $db WITH (FORCE)" >/dev/null 2>&1 || true; }
trap cleanup EXIT
psql "$PG_ADMIN_URL" -qc "CREATE DATABASE $db"
sqlx migrate run --source "$ROOT/backend/migrations" --database-url "$base/$db" >/dev/null
(cd "$ROOT/backend" && cargo build -q -p api)
DATABASE_URL="$base/$db" PASSWORD_PEPPER=pepper-staging-uji ADMIN_PASSWORD='kata-sandi-staging-1' \
  "$ROOT/backend/target/debug/api" admin:create --email staging-admin@contoh.test >/dev/null
psql "$base/$db" -qc "UPDATE wa_templates SET meta_status='APPROVED'"
docker run -d --rm --name "$rname" redis:7-alpine redis-server --maxmemory-policy allkeys-lru --appendonly yes --appendfsync everysec >/dev/null
docker run -d --rm --name "$rname2" redis:7-alpine >/dev/null   # konfigurasi bawaan (dev)
sleep 1

staging_env=(APP_ENV=staging "DATABASE_URL=postgres://app:Zx9-uji-staging@localhost:5433/$db" REDIS_URL=redis://localhost:6390 PASSWORD_PEPPER=pepper-staging-acak-2026
  OTP_HMAC_SECRET=otp-staging-acak-2026 JWT_SIGNING_KEYS=s1:QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVowMTIzNDU= JWT_CURRENT_KID=s1
  KEK_KEYS=1:ZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXphYmMwMTIzNDU= KEK_CURRENT=1 METRICS_BASIC_AUTH=ops:rahasia-staging-2026
  S3_ENDPOINT=https://s3.staging.contoh.test S3_BUCKET=media-staging S3_ACCESS_KEY=AKSTAGINGEXAMPLE S3_SECRET_KEY=sk-staging-uji-2026
  CORS_ALLOWED_ORIGINS=https://app.staging.contoh.test TOS_URL=https://staging.contoh.test/tos APP_URL=https://app.staging.contoh.test
  TRUST_PROXY=true)
# Koneksi pemeriksa lewat GOLIVE_DB_URL (DB uji bercredential dev); DATABASE_URL staging hanya diperiksa polanya.
out="$(env "${staging_env[@]}" GOLIVE_DB_URL="$base/$db" REDIS_CLI="docker exec $rname redis-cli" bash "$ROOT/scripts/check-golive.sh" 2>&1)" || { echo "$out"; fail "staging siap ditolak go-live"; }
grep -q 'NEEDS-HUMAN' <<<"$out" || fail "daftar NEEDS-HUMAN tidak tercetak"
grep -q 'semua butir otomatis lulus' <<<"$out" || { echo "$out"; fail "ringkasan tidak ada"; }
echo "$out" | grep -E "^(FAIL|go-live)" || true

# Negatif: lingkungan dev apa adanya harus gagal.
dev_out="$(env APP_ENV=dev GOLIVE_DB_URL="$base/$db" DATABASE_URL="$base/$db" REDIS_CLI="docker exec $rname2 redis-cli" OTP_TEST_CODE=123456 bash "$ROOT/scripts/check-golive.sh" 2>&1)" && fail "lingkungan dev lolos go-live"
grep -q 'FAIL' <<<"$dev_out" || fail "tidak ada butir gagal pada lingkungan dev"
ok "C13 staging-like lulus semua butir otomatis; dev gagal; NEEDS-HUMAN tercetak"
