#!/usr/bin/env bash
# Membangun dan menjalankan web (adapter-node) untuk E2E; API sudah dinaikkan oleh webServer lain.
set -euo pipefail
(cd web && npm run build >/dev/null)
export API_URL="${E2E_API_URL:-http://127.0.0.1:8080}"
export UPLOAD_ORIGIN="${S3_ENDPOINT:-http://localhost:9000}"   # unggahan KYC/foto langsung ke storage (CSP connect-src /seller)
# Tes berperan sebagai edge: IP uji dikirim lewat X-Forwarded-For dan dibaca web seperti di belakang Caddy.
export ADDRESS_HEADER=x-forwarded-for XFF_DEPTH=1
export HOST=127.0.0.1 PORT="${E2E_WEB_PORT:-4173}"
export ORIGIN="http://localhost:${PORT}"
exec node web/build
