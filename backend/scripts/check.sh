#!/usr/bin/env bash
# Gerbang lokal backend: format, lint, lalu seluruh tes dua kali. Berhenti pada kegagalan pertama.
# Butuh stack lokal (infra/docker-compose.yml) dan DATABASE_URL / REDIS_URL.
set -euo pipefail
cd "$(dirname "$0")/.."
export DATABASE_URL="${DATABASE_URL:-postgres://daridanke:daridanke@localhost:5433/daridanke}"
export REDIS_URL="${REDIS_URL:-redis://localhost:6379}"

cargo fmt --check
cargo clippy --all-targets -- -D warnings
python3 scripts/sql_concat_lint.py .
cargo run -q -p api -- lint:routes
for run in 1 2; do
  echo "== cargo test --workspace (run $run/2)"
  cargo test --workspace
done
echo "OK: fmt, clippy, dan tes (2x) lolos"
