#!/usr/bin/env bash
# Checklist go-live otomatis (GOLIVE-01, FRD §7.7). Dijalankan terhadap lingkungan sasaran (staging/prod): env dari proses,
# DATABASE_URL dan REDIS_URL menunjuk ke sasaran. Keluar 1 bila ada butir otomatis gagal; butir manusia dicetak NEEDS-HUMAN.
# REDIS_CLI mengganti perintah klien Redis (bawaan: redis-cli -u $REDIS_URL).
set -uo pipefail
fails=0
pass() { echo "PASS  $*"; }
bad() { echo "FAIL  $*"; fails=$((fails + 1)); }

# 1. Konfigurasi 12-factor: rahasia terisi, bukan nilai contoh/dev, tanpa kemudi uji.
case "${APP_ENV:-}" in staging|prod) pass "APP_ENV=$APP_ENV" ;; *) bad "APP_ENV harus staging atau prod (sekarang '${APP_ENV:-}')" ;; esac
for v in DATABASE_URL REDIS_URL PASSWORD_PEPPER OTP_HMAC_SECRET JWT_SIGNING_KEYS JWT_CURRENT_KID KEK_KEYS KEK_CURRENT \
         METRICS_BASIC_AUTH S3_ENDPOINT S3_BUCKET S3_ACCESS_KEY S3_SECRET_KEY CORS_ALLOWED_ORIGINS TOS_URL APP_URL; do
  val="${!v:-}"
  if [ -z "$val" ]; then bad "env $v kosong"; continue; fi
  if grep -qiE 'ganti-dengan|bukan-rahasia|minioadmin|changeme|e2e-|password123|:daridanke@' <<<"$val"; then bad "env $v berisi nilai contoh/dev"; else pass "env $v terisi"; fi
done
[ -z "${OTP_TEST_CODE:-}" ] && pass "OTP_TEST_CODE kosong" || bad "OTP_TEST_CODE tidak boleh diisi"
[ "${ENABLE_TEST_ROUTES:-false}" != true ] && pass "ENABLE_TEST_ROUTES mati" || bad "ENABLE_TEST_ROUTES harus false"
[ "${E2E_TEST_HOOKS:-}" != true ] && [ "${E2E_TEST_HOOKS:-}" != 1 ] && pass "E2E_TEST_HOOKS mati" || bad "E2E_TEST_HOOKS harus mati"
[ "${TRUST_PROXY:-false}" = true ] && pass "TRUST_PROXY=true (di belakang proxy tepercaya)" || bad "TRUST_PROXY harus true di belakang proxy agar IP klien benar"

# 2. Redis: allkeys-lru + AOF everysec.
rcli() { if [ -n "${REDIS_CLI:-}" ]; then $REDIS_CLI "$@"; else redis-cli -u "${REDIS_URL:-redis://localhost:6379}" "$@"; fi; }
policy="$(rcli CONFIG GET maxmemory-policy 2>/dev/null | tail -1)"
aof="$(rcli CONFIG GET appendonly 2>/dev/null | tail -1)"
fsync="$(rcli CONFIG GET appendfsync 2>/dev/null | tail -1)"
[ "$policy" = allkeys-lru ] && pass "Redis maxmemory-policy=allkeys-lru" || bad "Redis maxmemory-policy='$policy' (harus allkeys-lru)"
[ "$aof" = yes ] && [ "$fsync" = everysec ] && pass "Redis AOF everysec" || bad "Redis appendonly='$aof' appendfsync='$fsync' (harus yes/everysec)"

# 3-5. Basis data: template WA, SUPER_ADMIN, seed kategori dan setting.
# GOLIVE_DB_URL (opsional) hanya untuk koneksi pemeriksa; DATABASE_URL tetap diperiksa polanya di atas.
q() { psql "${GOLIVE_DB_URL:-${DATABASE_URL:-}}" -Atc "$1" 2>/dev/null; }
if [ -z "$(q 'SELECT 1')" ]; then
  bad "tidak dapat terhubung ke DATABASE_URL"
else
  pending="$(q "SELECT string_agg(name, ',') FROM wa_templates WHERE is_active AND meta_status <> 'APPROVED'")"
  total="$(q 'SELECT count(*) FROM wa_templates WHERE is_active')"
  if [ "${total:-0}" -gt 0 ] && [ -z "$pending" ]; then pass "semua $total template WA aktif berstatus APPROVED"; else bad "template WA belum APPROVED: ${pending:-tidak ada template}"; fi
  [ "$(q "SELECT count(*) FROM users WHERE role='ADMIN' AND admin_role='SUPER_ADMIN' AND status='ACTIVE'")" -ge 1 ] && pass "SUPER_ADMIN aktif ada" || bad "belum ada SUPER_ADMIN (jalankan api admin:create)"
  [ "$(q 'SELECT count(*) FROM categories')" -ge 7 ] && pass "seed kategori (>= 7)" || bad "seed kategori kurang dari 7"
  [ "$(q 'SELECT count(*) FROM system_settings')" -ge 80 ] && pass "seed pengaturan lengkap" || bad "seed pengaturan kurang dari 80 kunci"
  [ "$(q "SELECT count(*) FROM system_settings WHERE key='integrity_mode' AND value='\"REAL\"'")" = 1 ] && pass "integrity_mode=REAL" || bad "integrity_mode harus REAL (stub Play Integrity tidak boleh aktif)"
fi

echo
echo "NEEDS-HUMAN (tidak dapat diperiksa mesin):"
for item in \
  "Akun WhatsApp Business terverifikasi dan template benar-benar disetujui Meta (status di DB hanya cermin)" \
  "Play Console: dua aplikasi (com.daridanke.buyer, com.daridanke.seller) dibuat; AAB diunggah ke track internal" \
  "Firebase project dan google-services.json (rahasia CI) untuk kedua aplikasi" \
  "Kunci Play Integrity: PLAY_INTEGRITY_CERT_SHA256_BUYER/_SELLER = sidik jari keystore rilis" \
  "Bucket object storage produksi + kebijakan CORS (infra/s3-cors.json)" \
  "Domain dan sertifikat TLS; SPKI pin yang dipakai klien cocok dengan sertifikat produksi" \
  "Teks ToS/Privasi final dan dpo_contact terisi (keputusan hukum)" \
  "Redis managed/HA dan backup harian + latihan pemulihan di lingkungan nyata (RPO <= 15 mnt, RTO <= 2 jam)" \
  "Keystore rilis buyer.jks dan seller.jks tersimpan sebagai secret CI (berbeda satu sama lain)"; do
  echo "  [ ] $item"
done
if [ "$fails" -gt 0 ]; then echo; echo "go-live: $fails butir otomatis GAGAL"; exit 1; fi
echo; echo "go-live: semua butir otomatis lulus"
