## Gate 0 decisions

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | Ajukan komplain (T14/T16/T21), pesan, konfirmasi refund | Grant ◐ milik sendiri |
| SELLER | Tanggapi (`ACCEPT`/`CONTEST`), mark-paid | Grant ◐ toko sendiri |
| SELLER | Ajukan komplain/memicu T14 | Refuse `403 FORBIDDEN_ROLE` (R1) |
| BUYER | `/seller/*`, mark-paid | Refuse `403` |
| DISPUTE_MEDIATOR, SUPER_ADMIN | Putuskan, minta bukti, mark-defaulted, force | Grant |
| OPS_ADMIN | Baca sengketa; putuskan/force | Refuse `403` (matriks §2.2: putuskan hanya MEDIATOR, SUPER) |
| SUPPORT_VIEWER | Baca | Grant baca; aksi Refuse `403` |
| SYSTEM | `DISPUTE_SELLER_DEADLINE` (T17), `FINALIZE_DELIVERY_FAILED`, SLA alert | Grant |
| Pihak lain | Objek sengketa | Refuse `404 NOT_FOUND` |

### Data model
FRD §5.2: `disputes` (`reason`, `requested_amount`, `items`, `status`, `seller_deadline_at`, `admin_sla_at`, `decision`, `decision_amount`, `return_required`, indeks unik satu sengketa aktif per order), `dispute_evidence`, `dispute_messages`, `refund_ledger` (`dispute_id` unik, `due_at`, `seller_proof_media_id`).
Tambahan `[DERIVED]`: `refund_ledger.buyer_reported_not_received BOOLEAN DEFAULT false` (laporan `received=false`), `disputes.contest_deadline_at` (T21), `disputes.return_status TEXT` (retur, `[ASSUMPTION]` nilai `NONE|PICKED_UP|CONFIRMED`), kode strike `SELLER_DISPUTE_LOST`. Pengaturan dipakai: `complaint_window_hours`=24 (6–72), `dispute_seller_response_hours`=24 (6–72), `dispute_admin_sla_hours`=72 (24–168), `refund_settlement_hours`=48 (12–120), `delivery_failed_contest_hours`=24 `[DERIVED]`.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| POST `/buyer/orders/{id}/disputes` | T14/T16/T21 | AuthBuyer ◐ | `DisputeInput` + `Idempotency-Key` wajib |
| GET `/buyer/disputes`, `/buyer/disputes/{id}` | daftar/detail | AuthBuyer ◐ | |
| POST `/buyer/disputes/{id}/messages` | `{body, media_ids[]}` | AuthBuyer ◐ | maks 10 pesan pembeli |
| POST `/buyer/disputes/{id}/refund/confirm` | `{received, note?}` | AuthBuyer ◐ | |
| GET `/seller/disputes`, `/seller/disputes/{id}` | | AuthSeller ◐ | |
| POST `/seller/disputes/{id}/respond` | `{action, message, media_ids[]}` | AuthSeller ◐ | |
| POST `/seller/refunds/{id}/mark-paid` | `{proof_media_id?, note}` | AuthSeller ◐ | |
| GET `/admin/disputes`, `/admin/disputes/{id}` | antrean/detail + log | MEDIATOR+ (OPS/VIEWER baca) | urut `admin_sla_at` |
| POST `/admin/disputes/{id}/decision` | `{decision, amount?, return_required?, note}` | MEDIATOR, SUPER | re-auth `[VERIFY]` |
| POST `/admin/disputes/{id}/request-evidence` | `{to, message}` | MEDIATOR, SUPER | |
| POST `/admin/refunds/{id}/mark-defaulted`, `/force` | | MEDIATOR, SUPER | audit |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Data komplain tidak valid. | deskripsi/foto/video/nominal; catatan keputusan kosong; `amount` salah |
| 403 | `FORBIDDEN_ROLE` | Anda tidak berhak mengakses ini. | peran salah |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | bukan pemilik; media orang lain |
| 409 | `ALREADY_EXISTS` | Sudah ada komplain aktif untuk pesanan ini. | satu sengketa aktif |
| 409 | `INVALID_STATE_TRANSITION` | Perubahan status tidak diizinkan. | keputusan ganda; order REFUNDED diubah |
| 422 | `COMPLAINT_WINDOW_CLOSED` | Batas waktu komplain sudah berakhir. | T16/T21 di luar jendela |
| 422 | `IDEMPOTENCY_KEY_REUSED` | Kunci idempotensi sudah dipakai dengan data berbeda. | |
| 422 | `DISPUTE_MESSAGE_LIMIT` | Batas 10 pesan tercapai. | `[DERIVED]` |

### Events
`dispute.opened` → `komplain_baru_penjual` WA + FCM, notifikasi admin; `dispute.decided` → `keputusan_sengketa`; `refund.status_changed` → FCM ke pihak terkait; permintaan strike ke `fraud-reputation`: `BUYER_FALSE_CLAIM` (T18), `BUYER_NO_SHOW` (T19 konfirmasi), `SELLER_DISPUTE_LOST` (T17) `[DERIVED]`, `SELLER_REFUND_DEFAULT` (DEFAULTED). Job: `DISPUTE_SELLER_DEADLINE`, `DISPUTE_ADMIN_SLA_ALERT`, `REFUND_SETTLEMENT_CHECK`, `FINALIZE_DELIVERY_FAILED`.

### Test data per scenario step
| Fixture | Isi |
|---|---|
| `order-delivered` | `DELIVERED_PAID`, total 30000, `delivered_at` = now - 3 jam, PIN terverifikasi, 2 item (telur qty 10) |
| `order-out` | `OUT_FOR_DELIVERY` |
| `order-failed` | `DELIVERY_FAILED`, `failed_at` = now - 10 jam |
| `media-photo-ok` ×2, `media-video-30s`, `media-bad-magic`, `media-other-user` | dibuat lewat presign + complete di fixture |
| `dispute-open`, `dispute-contested`, `ledger-pending`, `ledger-claims-paid` | dibuat lewat API oleh skenario |
| `buyer-A/B`, `seller-A/B`, `mediator`, `admin-ops`, `admin-viewer` | storageState |
Tiap skenario membuat order dan sengketa unik; Clock dimajukan lewat hook uji.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Pembeli layar 5 (komplain), Web Admin layar 2 (mediasi). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`. Antrean sengketa memakai komponen `DataTable` yang sama. Sidebar admin hijau tua (`--sidebar-*` di tokens.css), top bar dengan breadcrumb dan avatar.
- Styling approach: Tailwind CSS (web), `ThemeData` (Flutter); tokens file: `web/tailwind.config.ts` (PROPOSED); shared components: `Table`, `Badge`, `Modal`, `Timeline`, `MediaGallery`; reference: lihat Design reference di atas

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| SELLER | Komplain | `/seller/disputes` | daftar, status, sisa waktu tanggapan | — | peran lain → penolakan | `Table`, `Badge` | 360, 768 |
| SELLER | Komplain › detail | `/seller/disputes/[id]` | bukti pembeli, Setuju/Bantah, unggah, Tandai sudah dibayar | data admin | toko lain → "Data tidak ditemukan." | `MediaGallery`, `Modal`, `Input` | 360, 768 |
| DISPUTE_MEDIATOR, SUPER_ADMIN | Sengketa | `/admin/disputes` | antrean SLA, filter | — | seller → "Anda tidak berhak mengakses halaman ini." | `Table`, `Badge` | 768, 1280 |
| DISPUTE_MEDIATOR, SUPER_ADMIN | Sengketa › detail | `/admin/disputes/[id]` | bukti, bantahan, log PIN/GPS, keputusan, catatan, minta bukti, paksa/wanprestasi | — | idem | `Timeline`, `MediaGallery`, `Modal` | 768, 1280 |
| OPS_ADMIN, SUPPORT_VIEWER | Sengketa | `/admin/disputes[/id]` | baca saja | tombol keputusan/paksa | aksi → `403` | idem | 768, 1280 |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (testID / accessibilityId) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | Form komplain | `dispute_reason_{code}`, `dispute_description`, `dispute_item_{id}`, `dispute_amount`, `dispute_add_photo`, `dispute_add_video`, `dispute_submit_btn`, `dispute_error_description` | upload `dispute_upload_retry`, error | tombol hilang bila jendela habis (`dispute_window_closed_text`) | kamera, media | unggah diantre ulang |
| android | BUYER | Daftar/detail sengketa | `dispute_list_item_{id}`, `dispute_status`, `dispute_timeline`, `dispute_message_input`, `dispute_send_btn`, `refund_confirm_yes_btn`, `refund_confirm_no_btn` | kosong, memuat | — | — | cache + banner |
| android | SELLER | Tanggapi sengketa | `seller_dispute_accept_btn`, `seller_dispute_contest_btn`, `seller_dispute_message`, `seller_dispute_add_photo`, `seller_dispute_deadline` | memuat | — | kamera | aksi nonaktif offline |
| android | SELLER | Refund | `seller_refund_markpaid_btn`, `seller_refund_proof_add` | — | — | kamera | — |

### Device journey (mobile only)
1. BUYER (android) membuka pesanan `DELIVERED_PAID`, menekan Ajukan Komplain, mengisi alasan `DAMAGED`, deskripsi, item, 2 foto, harus melihat status `OPEN` setelah kirim.
2. BUYER mengirim deskripsi pendek, harus melihat pesan error di bawah kolom tanpa request.
3. BUYER memutus jaringan saat unggah, harus melihat "Mengunggah ulang…" lalu selesai saat pulih.
4. SELLER (android) membuka sengketa, memilih Bantah dengan foto, harus melihat "Menunggu mediasi".

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB) | Channel (internal / store / TestFlight) |
|---|---|---|---|---|---|
| dev | `com.daridanke.buyer` / `com.daridanke.seller` | `--dart-define=API_BASE_URL` | debug keystore | APK debug `TODO(verify)` | emulator |
| prod | idem | prod | CI secret `buyer.jks` / `seller.jks` | AAB | Play internal (aksi owner) |

### Browser journey
1. SELLER membuka `/seller/disputes/[id]`, melihat bukti pembeli, memilih Bantah dengan teks dan foto, harus melihat status "Menunggu mediasi" dan sisa waktu hilang.
2. MEDIATOR membuka `/admin/disputes`, melihat sengketa tertua di atas, membuka detail, harus melihat bukti kedua pihak dan log PIN/GPS.
3. MEDIATOR memilih Refund sebagian 9000 tanpa catatan, harus melihat "Catatan keputusan wajib diisi."; mengisi catatan, harus melihat status `RESOLVED_REFUND`.
4. SELLER membuka `/seller/disputes/[id]` ledger, menekan "Tandai sudah dibayar" dengan bukti, harus melihat "Menunggu konfirmasi pembeli".
5. SELLER membuka `/admin/disputes` langsung, harus melihat penolakan.

### E2E scenarios
| Id | Type | Platform (web/android/ios) | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| disputes-refunds-C01 | common | api | BUYER, SELLER | — | T14 (R1), T16 DAMAGED + foto, seller ACCEPT, mark-paid, buyer confirm | statuses tiap langkah | `REFUNDED`, ledger `CONFIRMED_BY_BUYER` | order-delivered/out |
| disputes-refunds-C02 | common | android | BUYER | form + daftar sengketa | isi form, kirim, lihat status | status OPEN dan linimasa | `disputes` OPEN | order-delivered |
| disputes-refunds-C03 | common | android | SELLER | tanggapi sengketa | Bantah dengan foto | "Menunggu mediasi" | `SELLER_RESPONDED` | dispute-open |
| disputes-refunds-C04 | common | web | MEDIATOR | `/admin/disputes/[id]` | lihat log, putuskan REFUND_PARTIAL/REJECT, force | status, audit | `REFUNDED`/`COMPLETED`, ledger | dispute-contested |
| disputes-refunds-C05 | common | web | SELLER | `/seller/disputes/[id]` | Bantah; tandai sudah dibayar | status | `SELLER_CLAIMS_PAID` | dispute-open, ledger-pending |
| disputes-refunds-N01 | negative | api | BUYER | komplain | 25 jam setelah delivered | `422 COMPLAINT_WINDOW_CLOSED` | tak ada dispute | order-delivered |
| disputes-refunds-N02 | negative | api | BUYER | komplain | deskripsi 9, tanpa foto, 6 foto, video 31 s, nominal > total | `400 VALIDATION_ERROR` | tak ada dispute | media |
| disputes-refunds-N03 | negative | api | MEDIATOR | keputusan | ganda, PARTIAL tanpa/lebih amount, ubah REFUNDED | `409`, `400` | ledger sekali | dispute-open |
| disputes-refunds-N04 | negative | api | BUYER | komplain | tanpa key; key sama payload beda | `400`, `422 IDEMPOTENCY_KEY_REUSED` | tak ada dispute | — |
| disputes-refunds-N05 | negative | web | MEDIATOR | `/admin/disputes/[id]` | keputusan tanpa catatan | pesan wajib | tak berubah | dispute-open |
| disputes-refunds-N06 | negative | android | BUYER | form komplain | deskripsi pendek | error di kolom | tak ada request | order-delivered |
| disputes-refunds-E01 | edge | api | SYSTEM | `DISPUTE_SELLER_DEADLINE` | Clock +24 jam | dianggap setuju | `REFUNDED` | dispute-open |
| disputes-refunds-E02 | edge | api | BUYER, MEDIATOR | T21, T19, FINALIZE | sanggah 10 jam; 25 jam; upheld | `DISPUTED`; `422`; `DELIVERY_FAILED` | `is_final` | order-failed |
| disputes-refunds-E03 | edge | api | BUYER, MEDIATOR | refund | due_at lewat, `received=false`, mark-defaulted | toko SUSPENDED | `DEFAULTED` | ledger-claims-paid |
| disputes-refunds-E04 | edge | api | BUYER | komplain | dua request bersamaan (key beda) | satu sukses, satu `409` | satu dispute | order-delivered |
| disputes-refunds-E05 | edge | api | BUYER, MEDIATOR | pesan | pesan ke-11; minta bukti; retur | `422 DISPUTE_MESSAGE_LIMIT` | pesan tersimpan | dispute-open |
| disputes-refunds-E06 | edge | api | SYSTEM | SLA | Clock +72 jam | alert sekali | antrean prioritas | dispute-contested |
| disputes-refunds-E07 | edge | android | BUYER | unggah bukti | putus jaringan saat unggah | "Mengunggah ulang…" lalu selesai | media verified | order-delivered |
| disputes-refunds-M01 | mischief | api | BUYER B, SELLER B | sengketa | IDOR | `404 NOT_FOUND` | tak berubah | dispute lintas akun |
| disputes-refunds-M02 | mischief | api | SELLER | komplain | token seller ke endpoint buyer | `403 FORBIDDEN_ROLE` | tak berubah | order-out |
| disputes-refunds-M03 | mischief | api | OPS_ADMIN, SUPPORT_VIEWER | keputusan, force | peran salah | `403` | tak berubah | dispute-open |
| disputes-refunds-M04 | mischief | api | BUYER | bukti | magic-bytes salah; media orang lain | `400`; `404` | tak ada dispute | media-bad-magic |
| disputes-refunds-M05 | mischief | web | SELLER | `/admin/disputes` | URL langsung | penolakan | tak berubah | — |
| disputes-refunds-M06 | mischief | api | SELLER B, BUYER | mark-paid | penjual lain, pembeli | `404`, `403` | ledger tak berubah | ledger-pending |

### Open questions
None.

## Keputusan saat apply (2026-12-06, ditetapkan agen; konsisten dengan FRD)
- Re-auth mediator (menutup `[VERIFY]` SEC-03): hanya `POST /admin/disputes/{id}/decision` memanggil `require_reauth`; login mengisi `reauth_at`.
- Use case ada di `crates/db/src/dispute_flow.rs` (bukan `services/`). Urutan kunci: baris order lebih dulu, lalu baris sengketa (menserialkan keputusan bersamaan).
- Jendela komplain dihitung dari `delivered_at` + `complaint_window_hours` (inklusif). Satu sanggahan T21 per pesanan; kedua = `COMPLAINT_WINDOW_CLOSED`.
- T19 mengisi `orders.delivery_failed_final_at`; job `FINALIZE_DELIVERY_FAILED` (di-enqueue T12) mengisinya pada failed_at + jam sanggah. Strike `BUYER_NO_SHOW` sudah dibuat di T12.
- Sengketa sanggahan hanya boleh `DELIVERY_FAILED_UPHELD`; penjual hanya CONTEST (celah di frd-review A44). `REFUND_FULL` memakai total pesanan (nominal klien diabaikan). `requested_amount` default total pesanan (0 untuk T21).
- Setelah `seller_deadline_at`, respons penjual `409`; job menganggap setuju. `request-evidence` mengubah status ke UNDER_REVIEW dan tidak memperpanjang SLA.
- `mark-defaulted`: butuh laporan pembeli dan `now >= due_at`; toko disuspend, strike `SELLER_REFUND_DEFAULT`. Blacklist progresif milik `fraud-reputation`.
- Endpoint turunan `[DERIVED]`: `return-picked-up`, `return/confirm`, pesan penjual, URL bukti 3 peran; setting `dispute_buyer_message_limit`=10.
- Web: penjual membuka `/admin/disputes` mendapat halaman 403 layout ("Anda tidak memiliki akses."); teks "Anda tidak berhak mengakses halaman ini." hanya untuk 403 API.
- E2E: port stub WA/FCM di `playwright.config.ts` dapat diganti lewat `STUB_PORT` (port 9100 di host ini dipakai Dart DevTools).
