#!/usr/bin/env bash
# Membangun dan menjalankan web (adapter-node) untuk E2E; API sudah dinaikkan oleh webServer lain.
set -euo pipefail
(cd web && npm run build >/dev/null)
export API_URL="${E2E_API_URL:-http://127.0.0.1:8080}"
export HOST=127.0.0.1 PORT="${E2E_WEB_PORT:-4173}"
export ORIGIN="http://localhost:${PORT}"
exec node web/build
