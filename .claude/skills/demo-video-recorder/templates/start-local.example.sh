#!/usr/bin/env bash
# Menyalakan stack lokal untuk rekaman: API (database E2E baru + seed, Redis db 5 dikosongkan), web dev, dan akun demo.
# Dijalankan dari root repo SEBELUM setiap take supaya data selalu bersih. Hanya data buangan; tidak pernah ke produksi.
# Prasyarat: docker compose -f infra/docker-compose.yml up -d   (postgres 5433, redis, rustfs)
# Memakai start-api.sh milik E2E: APP_ENV=test, OTP tetap 123456, WA/FCM menunjuk stub (tidak ada pesan nyata).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
LOG="${DEMO_LOG_DIR:-/tmp}"

# Hanya proses demo ini yang dihentikan (API dan web dev di port 8080/5173), lalu dinyalakan ulang agar data bersih.
pkill -f "backend/target/debug/api --mode all" 2>/dev/null || true
pkill -f "web/node_modules/.bin/vite dev" 2>/dev/null || true
sleep 1
# setsid + </dev/null: proses latar tidak menahan pipe/terminal pemanggil.
setsid nohup bash e2e/support/start-api.sh >"$LOG/demo-api.log" 2>&1 </dev/null &
for _ in $(seq 1 90); do curl -sf -o /dev/null http://127.0.0.1:8080/healthz && break; sleep 2; done
curl -sf -o /dev/null http://127.0.0.1:8080/healthz || { echo "API tidak naik, lihat $LOG/demo-api.log"; exit 1; }

(cd web && exec setsid nohup npm run dev -- --host 127.0.0.1 >"$LOG/demo-web.log" 2>&1 </dev/null) &
for _ in $(seq 1 30); do curl -sf -o /dev/null http://127.0.0.1:5173/seller/login && break; sleep 1; done

# Akun demo. Penjual didaftarkan lewat API (OTP uji 123456); admin lewat CLI operator.
DEMO_SELLER_PHONE="${DEMO_SELLER_PHONE:-081200000001}"
H=(-H content-type:application/json -H X-App-Id:web-seller -H X-App-Version:1.0.0 -H X-Device-Id:demo-seller-01 -H X-Forwarded-For:10.77.0.1)
curl -s "${H[@]}" -X POST http://127.0.0.1:8080/api/v1/auth/seller/otp/request -d "{\"phone\":\"$DEMO_SELLER_PHONE\",\"purpose\":\"REGISTER\"}" -o /dev/null
curl -s "${H[@]}" -X POST http://127.0.0.1:8080/api/v1/auth/seller/register \
  -d "{\"phone\":\"$DEMO_SELLER_PHONE\",\"otp_code\":\"123456\",\"full_name\":\"Penjual Demo\",\"password\":\"Uji-Pass-2026!\",\"accept_tos\":true}" -o /dev/null
DATABASE_URL=postgres://daridanke:daridanke@localhost:5433/daridanke_e2e REDIS_URL=redis://localhost:6379/5 \
  PASSWORD_PEPPER=pepper-e2e-bukan-rahasia ADMIN_PASSWORD=kata-sandi-e2e-1 KEK_KEYS="1:BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU=" KEK_CURRENT=1 \
  backend/target/debug/api admin:create --email admin@daridanke.test --name "Admin Demo" 2>&1 | tail -1 || true
echo "siap: web http://127.0.0.1:5173  api http://127.0.0.1:8080  penjual $DEMO_SELLER_PHONE / Uji-Pass-2026!  admin admin@daridanke.test"
