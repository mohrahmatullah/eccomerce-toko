# DoD web-ui-polish (2026-12-12)

## Status: tahap 0 selesai (mockup dan spec); implementasi belum dimulai
- Audit: 14 temuan berkas:baris di design.md; 12 ditangani di change ini.
- Mockup: 56 bingkai (16 layar x 3 lebar, laci, sidebar diciutkan, keadaan, kontrol) di `design-system/daridanke/mockups.html`; dirender dan diperiksa; skrip Playwright tidak menemukan elemen melewati tepi bingkai.
- Spec: 2 file, 16 requirement, scenario C01-C13, N01-N02, E01-E02, M01-M02 dengan baris E2E; traceability diperbarui.
- Belum diverifikasi: perilaku `MediaQuery` pada SSR admin (fallback), tabel dengan data nyata, tangkapan layar aplikasi asli. Tidak ada kode di `web/src` yang diubah pada tahap ini.
- Sengaja tidak dijalankan: vitest, Playwright, build, lint (tidak ada kode berubah).
