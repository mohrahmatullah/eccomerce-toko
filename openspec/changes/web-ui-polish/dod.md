# DoD web-ui-polish (2026-12-12)

## Status: implementasi selesai, bukti di bawah (commit 2459d26 pada feature/web-ui-polish-impl)

## Bukti
| Cek | Hasil |
|---|---|
| vitest `src/lib/components` + `src/routes` (berkas yang diubah) | 41 berkas, 205 tes lulus (run penuh sebelumnya 51 berkas/266 tes lulus) |
| `npm run lint` (prettier, eslint, budget landing 52,9 KB) | bersih |
| `npm run check` | 0 error, 0 warning (522 berkas) |
| `npm run build` | selesai (adapter-node) |
| Playwright `web-ui-polish/web.spec.ts` (20 skenario: C01-C13, N01-N02, E01-E02, M01-M02) | 20 lulus, chromium, workers=1 |
| Playwright admin-console + seller-landing-dashboard + hardening-release (C09 axe) | 30 lulus |
| Playwright spec terkait lain (auth-rbac C04/M07, catalog-products, order-lifecycle-handover, disputes-refunds, fraud-reputation, store-onboarding-kyc, buyer-profile-reviews-privacy) | 32 lulus |
| Tangkapan layar nyata | 21 berkas di `evidence/` (360/768/1280), diperiksa visual |

## Temuan yang ditangkap E2E dan diperbaiki
- axe color-contrast pada item nav aktif admin (kelas warna ganda) → `AdminShell.svelte`.
- Overflow horizontal 360 px pada filter admin pesanan, sengketa, audit, pembeli → grid/wrap.

## Penyimpangan dari rencana (dicatat di design.md)
SkipLink di shell/layout (auth), bukan root; produk seller tetap kartu grid (spec diselaraskan); logout seller pindah ke Akun; panel riwayat pengaturan admin di bawah tabel; `width.rail` 4,5 rem [DERIVED].

## Tidak dijalankan
- Suite penuh vitest/backend/Playwright lintas semua change dan project firefox/webkit (instruksi: hanya layar yang diubah).
- Maestro/mobile dan backend (tidak tersentuh).
- Deploy, merge, `openspec archive` (menunggu pemilik).
- Playwright memakai `STUB_PORT=9101` karena port 9100 dipakai proses Dart lain di host.
