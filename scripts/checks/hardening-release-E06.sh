#!/usr/bin/env bash
# hardening-release-E06 (NFR-01): anggaran p95 (discovery <= 300 ms, endpoint lain <= 200 ms, checkout <= 500 ms) pada 5.000 toko.
# Memakai infra/k6/run.sh (k6 lewat Docker, build release). Berat: dijalankan terjadwal di CI, bukan tiap PR.
source "$(dirname "$0")/lib.sh"
command -v docker >/dev/null || skip "docker tidak ada"
[ -f "$ROOT/infra/k6/seed_stores.sql" ] || fail "seed 5.000 toko hilang"
[ "${RUN_K6:-0}" = 1 ] || skip "RUN_K6=1 untuk menjalankan (build release + 5.000 toko; berat)"
bash "$ROOT/infra/k6/run.sh"
bash "$ROOT/infra/k6/run-checkout.sh" >/dev/null   # p95 keranjang/quote/order <= 500 ms; hasil di infra/k6/results/checkout.txt
ok "E06 anggaran k6 terpenuhi (discovery/config/categories dan checkout)"
