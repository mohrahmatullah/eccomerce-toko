#!/usr/bin/env bash
# Smoke test pasca-deploy terhadap URL publik (tidak mengubah data). Pakai: bash scripts/smoke-deploy.sh https://app.contoh-domain.id
# Keluar 1 bila ada butir gagal. Melengkapi scripts/check-golive.sh (yang memeriksa env, Redis, dan DB dari dalam).
set -uo pipefail
base="${1:?pakai: smoke-deploy.sh <base-url https>}"; base="${base%/}"
case "$base" in https://*) ;; *) echo "FAIL  base URL harus https"; exit 1 ;; esac
fails=0
pass() { echo "PASS  $*"; }
bad() { echo "FAIL  $*"; fails=$((fails + 1)); }
code() { curl -s -o /dev/null -m 10 -w '%{http_code}' "$@"; }
body() { curl -s -m 10 "$@"; }

[ "$(code "$base/healthz")" = 200 ] && pass "/healthz 200" || bad "/healthz bukan 200"
[ "$(code "$base/readyz")" = 200 ] && pass "/readyz 200 (DB dan Redis terjangkau)" || bad "/readyz bukan 200"
[ "$(code "$base/api/v1/public/config")" = 200 ] && pass "/api/v1/public/config 200" || bad "/api/v1/public/config bukan 200"
cfg="$(body "$base/api/v1/public/config")"
grep -q '"dpo_contact":"[^"]\+"' <<<"$cfg" && pass "dpo_contact terisi" || bad "dpo_contact kosong"
grep -qi 'example\.\(com\|test\)' <<<"$cfg" && bad "public/config memuat nilai contoh (example.com): ganti sebelum go-live" || pass "public/config tanpa nilai contoh"
[ "$(code "$base/")" = 200 ] && pass "landing / 200" || bad "landing / bukan 200"
body "$base/" | grep -q 'Unduh APK Penjual' && pass "landing memuat tombol unduh APK" || bad "tombol unduh APK tidak ada"
[ "$(code "$base/seller")" != 000 ] && pass "/seller terjangkau" || bad "/seller tidak terjangkau"
m="$(code "$base/metrics")"; [ "$m" = 404 ] || [ "$m" = 401 ] && pass "/metrics tidak terbuka ($m)" || bad "/metrics terbuka ($m)"
[ "$(code "$base/api/v1/_test/ping")" != 200 ] && pass "rute uji tidak aktif" || bad "rute /_test aktif di produksi"
[ "$(code -X POST "$base/api/v1/seller/orders/export.csv")" != 200 ] && pass "endpoint penjual menolak tanpa token" || bad "endpoint penjual terbuka tanpa token"
hdr="$(curl -sI -m 10 "$base/")"
grep -qi '^strict-transport-security' <<<"$hdr" && pass "HSTS ada" || echo "WARN  HSTS tidak ada (opsional, tambah di Caddy bila domain final)"

echo
[ "$fails" -gt 0 ] && { echo "smoke: $fails butir GAGAL"; exit 1; }
echo "smoke: semua butir otomatis lulus. Butir manual: login penjual nyata, lihat dashboard, kirim notifikasi uji."
