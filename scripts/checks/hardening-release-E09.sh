#!/usr/bin/env bash
# hardening-release-E09: /metrics memuat seri wajib (tes cargo `metrics_series`) dan infra/prometheus/alerts.yml lolos promtool.
source "$(dirname "$0")/lib.sh"
(cd "$ROOT/backend" && cargo test -q --workspace --test metrics_series 2>&1 | tail -3)
rules="$ROOT/infra/prometheus/alerts.yml"
for alert in JobLagHigh WhatsAppFailureRatioHigh Http5xxRatioHigh DisputeAdminSlaOverdue; do
  grep -q "alert: $alert" "$rules" || fail "aturan alert $alert tidak ada"
done
if command -v promtool >/dev/null; then
  promtool check rules "$rules"
elif command -v docker >/dev/null && docker image inspect prom/prometheus >/dev/null 2>&1; then
  docker run --rm --entrypoint promtool -v "$rules:/rules.yml:ro" prom/prometheus check rules /rules.yml
else
  skip "promtool tidak ada (pasang promtool atau tarik image prom/prometheus); keberadaan aturan sudah diperiksa"
fi
ok "E09 seri /metrics dan aturan alert valid"
