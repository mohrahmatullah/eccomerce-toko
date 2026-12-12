#!/usr/bin/env bash
# Mengubah satu system_setting di database E2E lewat CLI operator (untuk flow Maestro yang butuh versi minimum/konsen baru).
# Pakai: bash e2e/support/set-setting.sh <key> '<json>'   contoh: privacy_version '"2"'
set -euo pipefail
cd "$(dirname "$0")/../.."
PG_ADMIN_URL="${E2E_PG_ADMIN_URL:-postgres://daridanke:daridanke@localhost:5433/postgres}"
export DATABASE_URL="${PG_ADMIN_URL%/*}/${E2E_DB_NAME:-daridanke_e2e}"
export REDIS_URL="${E2E_REDIS_URL:-redis://localhost:6379/5}"
export PASSWORD_PEPPER="${PASSWORD_PEPPER:-pepper-e2e-bukan-rahasia}"
export KEK_KEYS="${KEK_KEYS:-1:BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU=}" KEK_CURRENT="${KEK_CURRENT:-1}"
export JWT_SIGNING_KEYS="${JWT_SIGNING_KEYS:-e2e-1:CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=}" JWT_CURRENT_KID="${JWT_CURRENT_KID:-e2e-1}"
API=backend/target/debug/api
ADMIN_PASSWORD="${ADMIN_PASSWORD:-Uji-Pass-2026!aA}" "$API" admin:create --email e2e-admin@example.test >/dev/null 2>&1 || true
"$API" settings:set --key "$1" --value "$2" --by e2e-admin@example.test
