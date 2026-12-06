# DoD store-onboarding-kyc (2026-12-06)

Bukti = jalan langsung (live run) kecuali dicatat. Branch `feature/store-onboarding-kyc-followup`, PR #20. Hasil: **belum lulus** (lihat FAIL dan NEEDS-HUMAN).

## Gate 0
| Butir | Verdict | Bukti |
|---|---|---|
| Aktor, matriks peran, model data, API, event | PASS | `design.md` bagian Gate 0 decisions (code: dibaca) |
| Data uji per skenario | PASS | skenario 8.1 membuat data sendiri per tes (`e2e/support/stores.ts`) |
| Halaman dan perjalanan peramban; tanpa pertanyaan terbuka | PASS | `design.md` "Open questions: None."; A43 ditutup 2026-12-06 |

## Chapter A
| Butir | Verdict | Bukti / sebab |
|---|---|---|
| A1 Spec valid | PASS | `openspec validate store-onboarding-kyc --strict`: valid; 29 scenario, 29 baris E2E |
| A2 Requirement punya tes, tes ditulis dulu dan terlihat gagal | NEEDS-HUMAN | Tiap 29 id skenario punya tes (kecuali celah A5). Urutan test-first untuk tambahan 2026-12-06 tidak dibuktikan: kode ditulis sebelum tes (E06, A43, form ongkir). Tag: test-bug (proses) |
| A3 Tes unit + service/DB hijau di database baru | PASS | `backend/scripts/check.sh` exit 0 (fmt, clippy, `cargo test --workspace` 2x, `sqlx::test` database baru); vitest 67; flutter seller 88 |
| A4 Kontrak terbaru | PASS | `git diff --exit-code openapi/openapi.json` bersih; `gen_dart_api.py --check` exit 0; `cargo sqlx prepare --check --workspace` OK |
| A5 Playwright C/N/E/M hijau 2x | FAIL (tag: test) | `--project=api --project=chromium`: 24 lulus, 0 fixme, 2x. Tetapi 4 skenario spec bertanda `playwright` tidak ada di Playwright: N04, E03, M04, M05. Alasan: N04 membuat `service_areas` aktif global (mengganggu spec paralel), E03 butuh pesanan (dites Rust `seller_auto_close`), M04 menunggu 60 dtk, M05 butuh discovery dan pesanan (change `orders`). Perlu keputusan: ubah penandaan spec atau tambah tes |
| A6 Peran sampai ke aksinya; halaman/kontrol terlarang ditolak di layar dan API | PASS | M03 web (SUPPORT_VIEWER tanpa tombol) dan M03 API (403 `FORBIDDEN_ROLE`), N08 web, C09 API; Playwright hijau 2x |
| A5m Mobile: build debug + Maestro C/N/E/M 2x di emulator | FAIL (tag: test) | 9m.2 build debug dan 9m.4 Maestro C02 (versi ringkas sampai langkah 2) 2x hijau pada 2026-12-05. Hanya 1 flow dari skenario mobile; foto galeri tidak diotomasi. Tombol kirim ulang (`store_resubmit_button`) baru ditambah dan belum dijalankan di emulator |
| A6m Spesifik mobile (izin, offline, push, background, layar) | NEEDS-HUMAN | Tidak ada bukti di change ini untuk offline/reconnect dan ukuran layar; heartbeat dites widget saja |
| A7a Gaya: token saja, state, kontras; locator tanpa kelas CSS | PASS (sebagian bukti: code) | Tidak ada hex/`style=` di berkas web yang berubah; locator Playwright role/label/testid; kontras AA tidak diukur (NEEDS-HUMAN untuk form ongkir baru) |
| A7 Lint, type-check, migration-head bersih; tanpa skip baru | PASS | web `npm run lint`, svelte-check 0 error, `flutter analyze` bersih, `cargo clippy -D warnings`; grep `test.fixme/skip/#[ignore]` kosong |
| A8 Docs diperbarui | PASS | `docs/store-onboarding.md` (lanjutan 2026-12-06), `docs/media.md` (CORS), `frd-review.md` A43 |

## Chapter B (milik pemilik, tidak diperiksa)
| Butir | Verdict |
|---|---|
| B1 Keputusan hukum/bisnis | NEEDS-HUMAN (A43 diputuskan pengguna 2026-12-06, belum tertulis sebagai penandatanganan) |
| B2 Layar dibaca sebagai peran asli | NEEDS-HUMAN |
| B3 Review, merge, deploy | NEEDS-HUMAN (PR #20 belum di-review) |
| B4 Perangkat nyata, rilis bertanda tangan, Play Console | NEEDS-HUMAN |

## Catatan
- Celah nyata: form ongkir web tidak memuat nilai tersimpan; CORS bucket produksi belum dibuat (media-upload-pipeline 6.1).
- 12.1 tidak dicentang: A5 dan A5m FAIL, A2/A6m/B* NEEDS-HUMAN.
