# DoD mobile-maps (2026-12-12)

## Gate 0
- Keputusan pemilik tercatat di design.md. Open questions: None (package dan tile produksi menunggu pemilik: tasks 0.2, 0.3).

## Status
- Diimplementasikan di backend, `mobile-buyer`, dan `mobile-seller`. Bukti per tugas ada di tasks.md (Verified 2026-12-12 on e33afc9).
- Backend: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test --workspace` 490 lulus.
- Flutter: `flutter analyze` bersih; buyer 168 dan seller 135 tes widget lulus.
- Playwright api `e2e/tests/mobile-maps/api.spec.ts` 4/4, dua kali.
- Maestro `scripts/e2e-maps.sh all` (emulator `daridanke_api35`, APK dev baru): C01 C02 C03 E01 C07 C08 C09 C10 lulus, dua putaran berturut-turut.
- Terbuka: 0.3 sumber tile staging/prod berizin (pemilik, [VERIFY]); 2.3 klaster pin ditunda; C06 dan E02 hanya di tes widget (sumber tile publik tidak deterministik di emulator).
- Tile OSM publik hanya untuk `dev`; atribusi OpenStreetMap tampil di peta.
