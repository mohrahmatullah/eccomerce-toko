# FRD — DariDanKe (Hyperlocal Marketplace COD Berbasis Radius)

> Versi: 1.0 · Tanggal: 2026-12-02 · Status: Siap eksekusi AI Code Generator
> Stack: Flutter ×2 APK (Buyer, Seller) · Rust (Axum, SQLx, Tokio) · Svelte + TypeScript (SvelteKit, Tailwind) · PostgreSQL 16 + PostGIS 3

## Konvensi Dokumen (WAJIB dibaca generator kode)

| Konvensi | Aturan |
|---|---|
| ID | Semua primary key `UUID` (UUIDv7 dibuat di aplikasi Rust, `uuid` crate fitur `v7`). |
| Uang | `BIGINT` dalam **Rupiah utuh** (tanpa desimal). JSON: `number` integer. Dilarang float. |
| Waktu | DB `TIMESTAMPTZ` (UTC). API: ISO-8601 UTC `2026-12-02T10:00:00Z`. UI menampilkan `Asia/Jakarta` (WIB) / zona perangkat. |
| Koordinat | `GEOGRAPHY(Point,4326)` di DB. API: `{ "lat": -6.2, "lng": 106.8 }`. Urutan PostGIS = `(lng, lat)`. |
| Jarak | Meter (`INTEGER`) di DB/API. UI tampil km. |
| Telepon | Format E.164 (`+628123456789`). Normalisasi di backend. |
| Bahasa | UI `id-ID`. Kode error API bahasa Inggris `SCREAMING_SNAKE_CASE`, pesan `id-ID`. |
| Penamaan | Rust `snake_case`; JSON `snake_case`; TS interface mengikuti JSON `snake_case`; Dart model `fromJson` map `snake_case`. |
| Prefix ID fitur | `BUY-*` APK Pembeli, `SEL-*` APK Penjual & Web Mobile Penjual, `ADM-*` Web Admin, `SYS-*` sistem/worker, `SEC-*` keamanan. |

---

# 1. Executive Summary & Arsitektur Sistem

## 1.1 Ringkasan

**DariDanKe** adalah marketplace hyperlocal: pembeli melihat toko/produk dalam radius terdekat, memesan, dan **penjual mengantar sendiri**; pembayaran **COD (tunai saat barang diterima)**. Platform tidak memegang dana (non-custodial), sehingga seluruh desain berfokus pada: (a) kepercayaan dua arah saat serah-terima, (b) anti-order fiktif, (c) mediasi sengketa tanpa escrow, (d) integritas lokasi.

## 1.2 Celah pada Konsep Awal & Penyempurnaannya (Gap Analysis)

| # | Celah pada brief awal | Risiko | Penyempurnaan dalam FRD ini |
|---|---|---|---|
| G1 | State machine hanya garis besar | Status ambigu, race condition | Tabel transisi lengkap + guard + actor + side-effect (§3.3), transisi divalidasi di satu fungsi Rust (`OrderStateMachine`) dan trigger DB |
| G2 | COD tanpa verifikasi serah-terima | Klaim "barang tidak sampai"/"sudah bayar" fiktif | **PIN Serah-Terima 6 digit** (dilihat pembeli, dimasukkan penjual) + bukti foto + cek GPS penjual di dekat titik antar (§3.5) |
| G3 | Tidak ada ongkos kirim & minimum order | Penjual rugi mengantar jauh | Ongkir ditetapkan penjual (flat atau bertingkat per jarak), minimum order, dihitung server |
| G4 | Refund pada COD tidak terdefinisi (platform tak pegang uang) | Pembeli tidak terlindungi | Refund = **kewajiban tunai penjual**, dicatat di *Refund Ledger*, ada konfirmasi terima-uang dua sisi, eskalasi: penalti → suspend → blacklist (§3.7) |
| G5 | Fake GPS hanya "deteksi" | Mudah dibypass di sisi klien | Deteksi berlapis: flag `isMock`, **Play Integrity API**, heuristik server (kecepatan mustahil, akurasi, jitter), cek ulang lokasi saat checkout dan saat serah-terima (§7.2) |
| G6 | Isolasi APK hanya `applicationId` | Header `package` mudah dipalsukan | Isolasi utama via **JWT `aud` + `role` + `app` claim**, endpoint login terpisah per aplikasi, Play Integrity memverifikasi `packageName` + signing cert (§2.3) |
| G7 | Tidak ada stok-reservasi | Oversell | Stok dikurangi atomik saat `ACCEPTED` (opsional saat `PENDING`), `SELECT … FOR UPDATE`, kembali otomatis saat batal (§3.4) |
| G8 | Notifikasi hanya WhatsApp | WA gagal = penjual tak tahu pesanan, auto-cancel merugikan | **Outbox pattern** + retry + **FCM push** paralel + bunyi/alarm di APK Penjual + polling fallback; auto-cancel menunggu bila kegagalan pengiriman dari sisi platform terbukti (§SYS-02) |
| G9 | Tidak ada reputasi | Pembeli/penjual nakal berulang | Sistem *strike*, trust tier, rating dua arah, blacklist berbasis telepon+perangkat (§7.3) |
| G10 | Tautan aksi WA berisiko | Pembajakan akun/pesanan | Tautan WA hanya *deep link* ke order (`/o/{short_id}`), **tetap wajib login**; tidak membawa token otentikasi |
| G11 | Verifikasi penjual hanya OTP | Toko fiktif | KYC ringan: foto KTP, selfie, foto toko, approval admin sebelum toko tampil |
| G12 | Tidak ada audit | Sengketa admin tak terlacak | `order_status_history`, `admin_audit_logs` append-only, pengaturan global versioned |
| G13 | Tidak ada pelaporan/kontak buyer-seller aman | Nomor pribadi bocor | Nomor pembeli ke penjual hanya setelah `ACCEPTED`; chat order terbatas in-app (tanpa tukar nomor otomatis) |
| G14 | Tidak ada kepatuhan data | Risiko hukum (UU PDP) | Persetujuan privasi, hapus akun (anonimisasi), retensi data, enkripsi at-rest field sensitif (§7.6) |
| G15 | Tidak ada idempotensi/rate limit | Double-order, brute force PIN/OTP | `Idempotency-Key` wajib pada checkout, rate limit terpusat di **Redis**, lockout PIN/OTP (§7.4, §1.5) |
| G16 | Tidak ada operasi produksi | Tak siap rilis | Health check, migrasi, backup, observability, feature-flag via settings (§7.7) |

## 1.3 Diagram Arsitektur

```mermaid
flowchart LR
  subgraph Clients
    B[APK Pembeli<br/>Flutter<br/>com.daridanke.buyer]
    S[APK Penjual<br/>Flutter<br/>com.daridanke.seller]
    W[Web Svelte+TS<br/>/seller PWA mobile<br/>/admin Dashboard]
  end
  subgraph Backend[Rust Backend - Axum]
    API[REST API /api/v1]
    AUTH[Auth + RBAC + Integrity]
    GEO[Geolocation Engine]
    ORD[Order State Machine]
    WRK[Background Workers<br/>auto-cancel, outbox, dispute SLA, cleanup]
    WAG[WhatsApp Gateway Adapter]
  end
  DB[(PostgreSQL + PostGIS)]
  OBJ[(S3-compatible Object Storage<br/>foto/video)]
  RDS[(Redis<br/>cache, rate limit, lock, pub/sub)]
  WA[WhatsApp Cloud API]
  FCM[Firebase Cloud Messaging]
  PI[Google Play Integrity API]
  MAP[Peta: OpenStreetMap tiles / Google Maps SDK]

  B -->|HTTPS JWT aud=buyer| API
  S -->|HTTPS JWT aud=seller| API
  W -->|HTTPS JWT aud=seller-web / admin-web| API
  API --> AUTH --> ORD
  API --> GEO --> DB
  ORD --> DB
  WRK --> DB
  API --> RDS
  WRK --> RDS
  WRK --> WAG --> WA
  WA -->|Webhook status/pesan masuk| API
  WRK --> FCM
  AUTH --> PI
  API -->|presigned URL| OBJ
  B & S & W --> OBJ
  B & S --> MAP
```

## 1.4 Keputusan Arsitektur

| Topik | Keputusan | Alasan |
|---|---|---|
| Bentuk backend | Monolit modular Rust (satu binary, dua mode: `api` dan `worker`, dapat dijalankan satu atau dua proses) | Sederhana, atomik via transaksi DB |
| Job queue | Tabel `jobs` Postgres dengan `FOR UPDATE SKIP LOCKED` (**tetap di Postgres, bukan Redis**) | Durable, transaksional dengan perubahan status order; Redis hanya cache/akselerator, bukan sumber kebenaran |
| Rate limit | Redis (algoritma sliding-window/GCRA via skrip Lua atomik) untuk semua limit §6.10; tabel `rate_limit_counters` dihapus | Konsisten lintas instance, cepat |
| Real-time | FCM push + polling (`GET /orders?updated_since=`) + SSE untuk web (fan-out antar instance via Redis Pub/Sub) | Android hemat baterai, andal |
| Web | **Satu** proyek SvelteKit, route group `/seller` (PWA mobile-first, sesi `aud=seller-web`) dan `/admin` (sesi `aud=admin-web`, 2FA TOTP wajib) | Berbagi komponen, otorisasi terpisah |
| Penyimpanan media | S3-compatible (MinIO/R2/S3), upload via *presigned PUT*, validasi tipe/ukuran, pemindaian ekstensi + magic bytes | Backend tak jadi bottleneck |
| Peta | Flutter: `flutter_map` + OSM (atau Google Maps SDK); Web: MapLibre GL/Leaflet. Geocoding/reverse via layanan yang dapat diganti (Nominatim self-host / Google) | Hindari lock-in |
| WhatsApp | **WhatsApp Business Cloud API (Meta)** via template terdaftar; OTP juga dikirim via WA (fallback SMS provider opsional) | Template wajib untuk pesan inisiasi bisnis |
| Cache | **Redis 7** (lihat §1.5) | Kurangi beban DB pada discovery/setting, limit & lock terdistribusi |
| Skala awal | 1 region, target 5.000 toko, 100.000 pembeli, 10 req/s puncak ×10 | Cukup 1 API instance + 1 worker + 1 Postgres + 1 Redis |

## 1.5 Strategi Cache & Redis

**Prinsip:** PostgreSQL = sumber kebenaran. Redis hanya untuk cache, penghitung, kunci, dan pub/sub. **Redis mati ≠ sistem mati**: semua jalur degradasi ke DB; limit kritis (OTP/PIN/login) *fail-closed* (tolak bila tak bisa memeriksa), limit umum *fail-open* dengan limit in-memory lokal.

| Kunci Redis | Isi | TTL | Invalidasi / catatan |
|---|---|---|---|
| `cfg:{key}` | Nilai `system_settings` | 60 dtk | Hapus + publish `ch:settings` saat admin ubah |
| `cat:tree` | Pohon kategori aktif | 10 mnt | Hapus saat CRUD kategori |
| `store:{id}:card` | Data kartu/detail toko (tanpa status buka) | 60 dtk | Hapus saat toko/produk/radius/ongkir berubah |
| `store:{id}:open` | Status buka efektif | 30 dtk | Hapus saat toggle buka/tutup |
| `disc:{geohash7}:{radius}:{filterhash}` | Daftar ID toko hasil discovery (cell geohash ±150 m) | 30 dtk | Hanya ID + jarak kasar; **jarak & kelayakan akhir dihitung ulang** dari DB/PostGIS sebelum respons; checkout tidak pernah memakai cache ini |
| `quote:{quote_id}` | Quote checkout | 300 dtk | Hapus saat dipakai (`GETDEL`) |
| `rl:{bucket}:{key}` | Penghitung rate limit (§6.10) | sesuai jendela | Skrip Lua atomik |
| `otp:cool:{phone}` / `otp:cnt:{phone}` | Cooldown & kuota OTP | 60 dtk / 1 jam | Verifikasi OTP tetap atas `otp_requests` di DB |
| `pin:fail:{order_id}` | Percobaan PIN salah (cepat) | 30 mnt | Sumber kebenaran lockout di `order_handovers` |
| `login:fail:{account}` | Gagal login progresif | 15 mnt–24 jam | |
| `idem:{user}:{endpoint}:{key}` | Kunci idempotensi cepat (`SET NX`) | 24 jam | Jika ada → baca hasil dari DB; DB tetap pemutus |
| `integ:nonce:{hash}` | Anti-replay Play Integrity | 3 mnt | |
| `lock:order:{id}` | Kunci terdistribusi ringan (hindari thundering herd) | 10 dtk | **Bukan pengganti** `SELECT … FOR UPDATE` |
| `sess:revoked:{jti}` | Daftar cabut access token (logout/suspend) | sisa umur token (≤15 mnt) | Dicek middleware; suspend akun → set `user:revoked:{id}` |
| `dev:blocked:{fp}` | Cache blokir perangkat/blacklist | 5 mnt | Hapus saat admin blacklist |
| `seller:seen:{store_id}` | Heartbeat penjual (`SET` tiap 60 dtk) | 120 dtk | Ditulis ke DB (`last_seen_at`) setiap 5 mnt saja |
| `ch:orders:{store_id}` / `ch:orders:admin` | Pub/Sub event order untuk SSE web | — | Pesan hanya `{order_id,status,version}` |
| `ch:settings` | Pub/Sub invalidasi cache setting antar instance | — | |

**Aturan:** (1) data pribadi sensitif (PIN, NIK, token mentah, nomor telepon utuh) **dilarang** disimpan di Redis; (2) semua kunci wajib TTL; (3) pembuatan kunci hanya lewat registry `cache/keys.rs`; (4) Redis diamankan (`requirepass`/ACL, TLS, jaringan privat, tanpa akses publik); (5) stampede dicegah dengan `lock` + *jitter* TTL ±10%; (6) metrik hit-ratio, latensi, dan error Redis dipantau, alert jika hit-ratio discovery <50% atau Redis tak terjangkau >30 dtk; (7) tes wajib: perilaku saat Redis mati (failover ke DB) dan konsistensi invalidasi.

---

# 2. User Roles & Access Control Matrix (RBAC)

## 2.1 Aktor

| Role | Kode | Saluran | Keterangan |
|---|---|---|---|
| Pembeli | `BUYER` | APK Pembeli saja | Akun terpisah dari penjual meski nomor sama (unik per `(phone_e164, role)`) |
| Penjual (pemilik toko) | `SELLER` | APK Penjual + Web Mobile Penjual | Satu akun = satu toko (v1) |
| Admin | `ADMIN` dengan sub-peran | Web Admin | `SUPER_ADMIN`, `OPS_ADMIN`, `DISPUTE_MEDIATOR`, `SUPPORT_VIEWER` |
| Sistem | `SYSTEM` | Worker internal | Aktor pada `order_status_history` untuk auto-cancel dsb. |

## 2.2 Matriks Akses (✔ = boleh, ✖ = 403 `FORBIDDEN_ROLE`, ◐ = hanya data miliknya)

| Sumber daya / Aksi | BUYER | SELLER | SUPPORT_VIEWER | OPS_ADMIN | DISPUTE_MEDIATOR | SUPER_ADMIN |
|---|---|---|---|---|---|---|
| Registrasi/Login via APK Pembeli | ✔ | ✖ | ✖ | ✖ | ✖ | ✖ |
| Registrasi/Login via APK/Web Penjual | ✖ | ✔ | ✖ | ✖ | ✖ | ✖ |
| Login Web Admin (+TOTP) | ✖ | ✖ | ✔ | ✔ | ✔ | ✔ |
| Discovery toko/produk (`/buyer/discover/*`) | ✔ | ✖ | ✖ | ✖ | ✖ | ✖ |
| Keranjang & checkout | ◐ | ✖ | ✖ | ✖ | ✖ | ✖ |
| Lihat pesanan | ◐ milik sendiri | ◐ toko sendiri | ✔ baca | ✔ | ✔ | ✔ |
| Terima/tolak/proses/antar pesanan | ✖ | ◐ | ✖ | ✖ | ✖ | ✖ |
| Batalkan pesanan | ◐ (sebelum `OUT_FOR_DELIVERY`) | ◐ (alasan wajib) | ✖ | ✔ paksa | ✔ paksa | ✔ paksa |
| Ajukan komplain/refund | ◐ | ✖ | ✖ | ✖ | ✖ | ✖ |
| Tanggapi komplain | ✖ | ◐ | ✖ | ✖ | ✖ | ✖ |
| Putuskan sengketa | ✖ | ✖ | ✖ | ✖ | ✔ | ✔ |
| CRUD produk | ✖ | ◐ | ✖ | ✖ | ✖ | ✖ |
| Atur radius/jam/ongkir toko | ✖ | ◐ (dalam batas global) | ✖ | ✖ | ✖ | ✖ |
| Approve/reject/suspend toko | ✖ | ✖ | ✖ | ✔ | ✖ | ✔ |
| Suspend/blacklist pembeli | ✖ | ✖ | ✖ | ✔ | ✔ | ✔ |
| Pengaturan global, template WA, kategori | ✖ | ✖ | ✖ | ✔ (kategori, template) | ✖ | ✔ (semua) |
| Kelola akun admin, lihat audit log | ✖ | ✖ | ✖ | ✖ | ✖ | ✔ |
| Lihat log WA | ✖ | ✖ | ✔ | ✔ | ✔ | ✔ |

## 2.3 Isolasi Autentikasi Antar-APK (berlapis)

| Lapis | Mekanisme | Ditegakkan di |
|---|---|---|
| L1 Package ID | `applicationId`: `com.daridanke.buyer` dan `com.daridanke.seller`; keystore penandatangan **berbeda** | Build Flutter (flavor tunggal per proyek, 2 repo/proyek terpisah) |
| L2 Endpoint terpisah | Login/registrasi: `/auth/buyer/*`, `/auth/seller/*`, `/auth/admin/*`. Endpoint login buyer menolak akun `SELLER` dengan `403 ROLE_MISMATCH` dan sebaliknya | Router Axum |
| L3 JWT claims | Access token: `sub`, `role`, `aud` ∈ {`daridanke-buyer`,`daridanke-seller`,`daridanke-seller-web`,`daridanke-admin-web`}, `app_pkg`, `did` (device id), `jti`, `exp` (15 mnt), `iss` | Middleware `require_role()` + `require_audience()` |
| L4 Header klien | `X-App-Id` (package/identitas web), `X-App-Version`, `X-Device-Id`. Dibandingkan dengan klaim `app_pkg`; mismatch → 401 | Middleware. **Catatan:** header dapat dipalsukan, sehingga hanya sebagai *defense in depth*, bukan kontrol utama |
| L5 App Attestation | **Play Integrity API**: token integritas dikirim saat login & checkout/serah-terima; backend memverifikasi `packageName`, `certificateSha256Digest`, `appRecognitionVerdict=PLAY_RECOGNIZED`, `deviceRecognitionVerdict ⊇ MEETS_DEVICE_INTEGRITY`, nonce hasil hash request | Modul `integrity` Rust |
| L6 Route guard | Setiap handler dideklarasikan dengan extractor `AuthBuyer`, `AuthSeller`, `AuthAdmin(perm)`; handler tanpa extractor tidak dapat dikompilasi di grup rute terproteksi (lint CI) | Rust type system |
| L7 Kepemilikan objek | Query selalu menyertakan `buyer_id = $auth` / `store_id = $auth_store` (cegah IDOR). Tes otomatis IDOR wajib | Repository layer |

**Refresh token:** opaque 256-bit acak, disimpan **hash SHA-256** di DB, terikat `device_id` + `aud`, *rotation* tiap pakai; pemakaian ulang token lama = **reuse detection** → revoke seluruh *token family* + paksa login ulang. Masa berlaku 30 hari (buyer/seller), 8 jam (admin).

---

# 3. End-to-End Business Flow & Order State Machine

## 3.1 Alur Utama (Happy Path COD)

```mermaid
sequenceDiagram
  participant B as Pembeli (APK)
  participant API as Rust API
  participant DB as Postgres
  participant WRK as Worker
  participant WA as WhatsApp
  participant S as Penjual (APK/Web)

  B->>API: GET /buyer/discover/stores?lat&lng&radius (GPS + integrity)
  B->>API: POST /buyer/cart/items
  B->>API: POST /buyer/checkout/quote (hitung ongkir, validasi radius)
  B->>API: POST /buyer/orders (Idempotency-Key, lokasi alamat, integrity)
  API->>DB: TX: validasi, snapshot harga, buat order PENDING_SELLER, job auto-cancel
  API-->>B: 201 order + handover_pin_hint (PIN belum ditampilkan)
  WRK->>WA: kirim template order_baru ke penjual (outbox)
  WRK->>S: FCM push + alarm
  S->>API: POST /seller/orders/{id}/accept
  API->>DB: TX: kurangi stok, status ACCEPTED, jadwalkan batas siap
  S->>API: POST /seller/orders/{id}/preparing
  S->>API: POST /seller/orders/{id}/dispatch (status OUT_FOR_DELIVERY; PIN diterbitkan ke pembeli)
  S->>B: Antar barang; pembeli cek barang, bayar tunai
  B-->>S: Sebut PIN 6 digit
  S->>API: POST /seller/orders/{id}/deliver {pin, gps, foto_opsional}
  API->>DB: TX: verifikasi PIN & jarak, status DELIVERED_PAID, jadwalkan COMPLETED (jendela komplain)
  WRK->>DB: setelah jendela komplain tanpa sengketa -> COMPLETED
  B->>API: POST /buyer/orders/{id}/review
```

## 3.2 Daftar Status

| Status | Final? | Arti |
|---|---|---|
| `PENDING_SELLER` | ✖ | Menunggu konfirmasi penjual (timer `seller_response_timeout`) |
| `ACCEPTED` | ✖ | Penjual menerima; stok dikunci |
| `PREPARING` | ✖ | Sedang disiapkan |
| `OUT_FOR_DELIVERY` | ✖ | Dalam pengantaran; PIN aktif |
| `DELIVERED_PAID` | ✖ | PIN valid; tunai diterima; jendela komplain berjalan |
| `COMPLETED` | ✔ | Jendela komplain berakhir / pembeli konfirmasi / sengketa ditolak |
| `REJECTED_BY_SELLER` | ✔ | Penjual menolak sebelum `ACCEPTED` |
| `CANCELLED_BY_BUYER` | ✔ | Pembeli membatalkan |
| `CANCELLED_BY_SELLER` | ✔ | Penjual membatalkan setelah `ACCEPTED` (kena penalti) |
| `AUTO_CANCELLED` | ✔ | Worker membatalkan (timeout penjual / tidak dikirim tepat waktu) |
| `DELIVERY_FAILED` | ✔ | Pembeli tidak ada/menolak tanpa alasan sah; bukti penjual diverifikasi |
| `DISPUTED` | ✖ | Komplain/refund diajukan & sedang dimediasi |
| `REFUNDED` | ✔ | Sengketa dimenangkan pembeli (penuh/sebagian) dan pengembalian dana dikonfirmasi/dipaksa |

## 3.3 Tabel Transisi (satu-satunya sumber kebenaran)

| # | Dari → Ke | Aktor | Guard / Validasi | Side-effect |
|---|---|---|---|---|
| T1 | `∅` → `PENDING_SELLER` | BUYER | Toko aktif & buka & terverifikasi; alamat dalam radius efektif; semua item aktif & stok ≥ qty; subtotal ≥ min order; total ≤ batas COD tier buyer; tidak di-blacklist; idempotency; rate limit; integritas GPS lolos | Snapshot harga/nama/satuan/ongkir; buat `jobs(AUTO_CANCEL_SELLER_TIMEOUT)`; outbox WA+FCM ke penjual; kosongkan keranjang item terkait |
| T2 | `PENDING_SELLER` → `ACCEPTED` | SELLER | Order milik tokonya; belum lewat timeout; stok tersedia (re-lock `FOR UPDATE`) | Kurangi stok; buka nomor pembeli untuk penjual; jadwalkan `jobs(AUTO_CANCEL_NOT_DISPATCHED)`; push ke pembeli |
| T3 | `PENDING_SELLER` → `REJECTED_BY_SELLER` | SELLER | Alasan wajib (enum + teks) | Tidak ada stok yang dikurangi; hitung *reject rate* penjual (tanpa strike bila alasan = `OUT_OF_STOCK` valid sampai ambang) |
| T4 | `PENDING_SELLER` → `CANCELLED_BY_BUYER` | BUYER | Belum diterima | Hapus job timeout; tanpa penalti |
| T5 | `PENDING_SELLER` → `AUTO_CANCELLED` | SYSTEM | `now ≥ expires_at` | Notifikasi kedua pihak; `seller.missed_orders++` |
| T6 | `ACCEPTED` → `PREPARING` | SELLER | — | Push ke pembeli |
| T7 | `ACCEPTED`/`PREPARING` → `CANCELLED_BY_BUYER` | BUYER | Maks. `buyer_cancel_after_accept_window` (default 5 mnt sejak ACCEPTED) tanpa penalti; setelahnya diperbolehkan **dengan strike** selama belum `OUT_FOR_DELIVERY` | Stok dikembalikan; strike buyer bila di luar jendela gratis |
| T8 | `ACCEPTED`/`PREPARING` → `CANCELLED_BY_SELLER` | SELLER | Alasan enum wajib | Stok kembali; **strike seller** kecuali alasan `BUYER_UNREACHABLE`/`ADDRESS_INVALID` terbukti (chat/log) |
| T9 | `ACCEPTED`/`PREPARING` → `AUTO_CANCELLED` | SYSTEM | Belum `OUT_FOR_DELIVERY` hingga `dispatch_deadline` | Stok kembali; strike seller |
| T10 | `PREPARING` → `OUT_FOR_DELIVERY` | SELLER | Lokasi penjual (GPS) dalam radius toko + toleransi; integrity ok | **Terbitkan PIN 6 digit** (ditampilkan di APK Pembeli, hash di DB); job `OUT_FOR_DELIVERY_OVERDUE` |
| T11 | `OUT_FOR_DELIVERY` → `DELIVERED_PAID` | SELLER | PIN benar (maks. 5 percobaan, lockout) **dan** GPS penjual ≤ `handover_max_distance_m` (default 150 m) dari titik antar (atau alasan override + foto) | Catat `delivered_at`, bukti; jadwalkan `COMPLETE_ORDER` pada `now + complaint_window_hours` |
| T12 | `OUT_FOR_DELIVERY` → `DELIVERY_FAILED` | SELLER | ≥ `delivery_failed_min_wait_min` (15 mnt) sejak tiba; bukti foto lokasi + log panggilan/chat; GPS dekat titik antar | **Strike buyer** (bila terverifikasi); pembeli bisa menyanggah dalam 24 jam → `DISPUTED` |
| T13 | `OUT_FOR_DELIVERY` → `CANCELLED_BY_BUYER` | BUYER | Hanya jika penjual belum tiba (jarak > 300 m) & alasan; atau atas kesepakatan | Strike ringan |
| T14 | `OUT_FOR_DELIVERY` → `DISPUTED` | BUYER/SELLER | Masalah saat serah-terima (mis. barang tak sesuai, penjual minta tambahan uang) | Freeze job selesai |
| T15 | `DELIVERED_PAID` → `COMPLETED` | SYSTEM / BUYER | Jendela komplain habis atau pembeli klik "Pesanan Diterima Baik" | Hitung rating, statistik penjual |
| T16 | `DELIVERED_PAID` → `DISPUTED` | BUYER | Dalam `complaint_window_hours` (default 24); alasan enum + ≥1 foto/video (kecuali alasan `NOT_RECEIVED`) | Buat `disputes`; notif penjual & admin; tahan `COMPLETE_ORDER` |
| T17 | `DISPUTED` → `REFUNDED` | ADMIN (mediator) / sistem (penjual setuju) | Keputusan `REFUND_FULL`/`REFUND_PARTIAL`; atau penjual menyetujui | Buat `refund_ledger`; instruksi pengembalian tunai; tenggat `refund_settlement_hours`; strike seller |
| T18 | `DISPUTED` → `COMPLETED` | ADMIN | Keputusan `REJECT_COMPLAINT` | Catat *false claim* → strike buyer bila terbukti fiktif |
| T19 | `DISPUTED` → `DELIVERY_FAILED` | ADMIN | Sanggahan pembeli ditolak | Konfirmasi strike buyer |
| T20 | `REFUNDED` | — | Final; hanya `refund_ledger.status` yang berubah (`PENDING`→`CONFIRMED_BY_BUYER`/`FORCED_BY_ADMIN`/`DEFAULTED`) | `DEFAULTED` → suspend penjual |

**Aturan umum:** transisi di luar tabel → `409 INVALID_STATE_TRANSITION`. Setiap transisi ditulis ke `order_status_history` dalam transaksi yang sama. Pembaruan memakai *optimistic locking* (`version` kolom) + `SELECT … FOR UPDATE` pada baris order.

```mermaid
stateDiagram-v2
  [*] --> PENDING_SELLER: T1 checkout
  PENDING_SELLER --> ACCEPTED: T2
  PENDING_SELLER --> REJECTED_BY_SELLER: T3
  PENDING_SELLER --> CANCELLED_BY_BUYER: T4
  PENDING_SELLER --> AUTO_CANCELLED: T5 timeout
  ACCEPTED --> PREPARING: T6
  ACCEPTED --> CANCELLED_BY_BUYER: T7
  PREPARING --> CANCELLED_BY_BUYER: T7
  ACCEPTED --> CANCELLED_BY_SELLER: T8
  PREPARING --> CANCELLED_BY_SELLER: T8
  ACCEPTED --> AUTO_CANCELLED: T9
  PREPARING --> AUTO_CANCELLED: T9
  PREPARING --> OUT_FOR_DELIVERY: T10 terbit PIN
  OUT_FOR_DELIVERY --> DELIVERED_PAID: T11 PIN valid
  OUT_FOR_DELIVERY --> DELIVERY_FAILED: T12
  OUT_FOR_DELIVERY --> CANCELLED_BY_BUYER: T13
  OUT_FOR_DELIVERY --> DISPUTED: T14
  DELIVERED_PAID --> COMPLETED: T15
  DELIVERED_PAID --> DISPUTED: T16
  DISPUTED --> REFUNDED: T17
  DISPUTED --> COMPLETED: T18
  DISPUTED --> DELIVERY_FAILED: T19
  COMPLETED --> [*]
  REFUNDED --> [*]
  DELIVERY_FAILED --> [*]
  AUTO_CANCELLED --> [*]
  CANCELLED_BY_BUYER --> [*]
  CANCELLED_BY_SELLER --> [*]
  REJECTED_BY_SELLER --> [*]
```

## 3.4 Reservasi Stok

- Stok dikurangi **saat `ACCEPTED`** (T2) dalam transaksi: `UPDATE products SET stock = stock - $qty WHERE id=$id AND stock >= $qty` (0 baris terpengaruh → `409 INSUFFICIENT_STOCK`, penjual diminta sesuaikan/tolak).
- Saat checkout (T1) stok hanya divalidasi (tidak dikunci) agar pesanan fiktif tidak mengunci stok. Produk `track_stock=false` (mis. makanan jadi) melewati pengurangan stok.
- Dikembalikan otomatis pada T4/T7/T8/T9 (hanya bila sudah dikurangi: flag `order_items.stock_deducted`).

## 3.5 Protokol PIN Serah-Terima COD (dua arah)

1. Saat T10, backend membuat `pin` 6 digit acak (CSPRNG), menyimpan `pin_hash = argon2id(pin, salt)` + `pin_expires_at` (= `out_for_delivery_max_minutes`, default 180 mnt). PIN **hanya dikirim ke APK Pembeli** (endpoint `GET /buyer/orders/{id}/handover`) dan push; **tidak pernah** ke penjual/WA.
2. Pembeli memeriksa barang & membayar tunai sesuai `total_amount`, lalu **menyebutkan PIN** ke penjual.
3. Penjual memasukkan PIN di app (`POST …/deliver`). Maks. 5 percobaan salah → kunci 30 menit & flag ke admin; PIN kedaluwarsa → penjual harus `request-new-pin` (alasan; dicatat, pembeli diberi notifikasi).
4. Perlindungan **pembeli**: PIN = persetujuan eksplisit pembeli; sebelum PIN dibagikan pembeli dapat menolak barang → `DISPUTED` (T14). Layar PIN pembeli menampilkan peringatan "Jangan berikan PIN sebelum barang diperiksa & dibayar".
5. Perlindungan **penjual**: status `DELIVERED_PAID` hanya sah dengan PIN + GPS dekat titik antar + (opsional kebijakan) foto serah-terima; klaim "tidak diterima" setelahnya wajib bukti dan bisa dibantah dengan log PIN, GPS, waktu.
6. Fallback pembeli tidak responsif: T12 (`DELIVERY_FAILED`) dengan syarat bukti; pembeli bisa menyanggah.
7. Alternatif QR: PIN juga dapat ditampilkan sebagai QR; penjual memindai (hasil identik dengan input PIN).

## 3.6 Sinkronisasi Radius Dua Arah

**Radius efektif toko→pembeli:**
```
effective_radius_m = LEAST(store.delivery_radius_m, settings.radius_global_max_m)
eligible(store, buyer_point, buyer_filter_m) :=
     store.status = 'ACTIVE' AND store.verified
 AND ST_DWithin(store.location, buyer_point, effective_radius_m)     -- pembeli di dalam jangkauan toko
 AND ST_DWithin(store.location, buyer_point, buyer_filter_m)         -- sesuai filter pembeli
 AND store.delivery_radius_m >= settings.radius_global_min_m
```
- `buyer_filter_m` ∈ opsi {1000, 3000, 5000, 10000}, dibatasi ≤ `radius_global_max_m`.
- Produk hanya muncul bila toko `eligible` **dan** `products.is_active` **dan** (stok>0 atau `track_stock=false`).
- **Titik acuan** = lokasi GPS saat browsing (terverifikasi). Saat **checkout**, pengecekan ulang memakai **koordinat alamat antar** pembeli + GPS saat ini: keduanya harus dalam radius efektif toko (mencegah browse dari dekat, kirim ke jauh). Selisih GPS ↔ alamat antar > `address_gps_mismatch_m` (default 500 m) → minta konfirmasi pin peta (dicatat, bukan blokir otomatis).
- Jarak ditampilkan = `ST_Distance` (geodesik). Urutan default = jarak terdekat.
- Perubahan radius oleh penjual berlaku untuk pesanan baru; pesanan berjalan tidak terpengaruh.

## 3.7 Pembatalan, Auto-Cancel, Komplain & Refund (COD non-custodial)

**Prinsip:** karena tidak ada dana di platform, "refund" berarti penjual mengembalikan uang tunai (dan pembeli mengembalikan barang bila diminta). Platform menjamin lewat bukti, mediasi, ledger, dan sanksi.

| Skenario | Alur |
|---|---|
| Pembeli batal sebelum diterima | T4, tanpa penalti |
| Pembeli batal setelah diterima (≤5 mnt) | T7 tanpa penalti; >5 mnt = strike |
| Penjual tidak respons | T5, timer default 10 mnt; pengingat WA+push pada menit ke-3 & ke-7 |
| Penjual tidak mengantar | T9 di `dispatch_deadline` (default 90 mnt sejak ACCEPTED); strike |
| Barang tidak sesuai/rusak/kurang/salah (setelah diterima) | T16 dengan bukti foto/video ≤ 24 jam |
| Barang tidak diterima padahal DELIVERED_PAID | T16 alasan `NOT_RECEIVED`; admin cek PIN-log, GPS, waktu |
| Penjual setuju refund | Penjual `accept` pada dispute → T17 langsung |
| Penjual menolak | Penjual unggah bantahan (teks+foto) dalam `dispute_seller_response_hours` (default 24); tak menjawab = dianggap setuju |
| Mediasi admin | Mediator melihat timeline, bukti, log; keputusan: `REFUND_FULL`, `REFUND_PARTIAL(amount)`, `REJECT_COMPLAINT`; SLA 72 jam |
| Eksekusi refund | `refund_ledger` status `PENDING` → penjual mengembalikan tunai/transfer ke pembeli (di luar platform) → pembeli konfirmasi `CONFIRMED_BY_BUYER`; bila tidak ada konfirmasi dalam `refund_settlement_hours` (48) → admin tandai `DEFAULTED` bila pembeli melaporkan belum menerima → suspend toko + blacklist progresif |
| Retur barang | Opsional pada keputusan (`return_required=true`); penjual mengambil barang; konfirmasi dua sisi |
| Komplain palsu | Strike buyer; pengulangan = batasi fitur komplain / suspend |

## 3.8 Alur Toko & Akun

- **Registrasi penjual:** nomor WA → OTP → data akun & toko → titik koordinat di peta (pin + GPS) → unggah KTP, selfie, foto toko → status `PENDING_REVIEW` → admin `APPROVED` (toko tampil) / `REJECTED` (alasan; bisa ajukan ulang).
- **Perubahan titik lokasi toko** setelah aktif: butuh re-approval admin (cegah manipulasi radius), maksimal 1× per 30 hari.
- **Toko buka/tutup:** manual + jam operasional terjadwal; toko tutup tidak tampil/ tidak bisa di-checkout; pesanan berjalan tetap diproses.
- **Penjual tidak aktif:** heartbeat dari app; toko yang tidak membuka app >X jam saat status "buka" otomatis ditandai *kemungkinan offline* (badge) dan peringatan checkout.

---

# 4. Functional Requirements Detail per Modul

Format tiap fitur: **ID · User Story · Acceptance Criteria (AC) · Edge Cases (EC) · Validasi Input (VAL)**.

## 4.0 Pengaturan Global (dikelola Admin, dibaca semua modul) — `system_settings`

| Key | Default | Rentang | Keterangan |
|---|---|---|---|
| `radius_global_min_m` | 500 | 200–2000 | Radius minimum yang boleh diset penjual |
| `radius_global_max_m` | 10000 | 2000–25000 | Radius maksimum penjual & filter pembeli |
| `buyer_radius_options_m` | [1000,3000,5000,10000] | — | Opsi filter pembeli |
| `seller_response_timeout_sec` | 600 | 120–1800 | Auto-cancel PENDING_SELLER |
| `dispatch_deadline_min` | 90 | 30–240 | ACCEPTED→OUT_FOR_DELIVERY maksimal |
| `out_for_delivery_max_min` | 180 | 60–360 | Masa berlaku PIN |
| `buyer_free_cancel_window_sec` | 300 | 0–900 | Batal gratis setelah ACCEPTED |
| `complaint_window_hours` | 24 | 6–72 | Jendela komplain setelah DELIVERED_PAID |
| `dispute_seller_response_hours` | 24 | 6–72 | |
| `dispute_admin_sla_hours` | 72 | 24–168 | |
| `refund_settlement_hours` | 48 | 12–120 | |
| `handover_max_distance_m` | 150 | 50–500 | Jarak penjual–titik antar saat PIN |
| `address_gps_mismatch_m` | 500 | 100–2000 | |
| `cod_max_amount_new_buyer` | 150000 | — | Batas COD buyer tier `NEW` |
| `cod_max_amount_trusted` | 1000000 | — | Tier `TRUSTED` |
| `max_active_orders_per_buyer` | 3 | 1–10 | |
| `max_orders_per_buyer_per_day` | 10 | — | |
| `strike_threshold_cod_ban` | 3 | — | Strike 30 hari → COD diblokir 7 hari |
| `strike_threshold_suspend` | 5 | — | → suspend; ≥7 / pengulangan → blacklist |
| `otp_ttl_sec`/`otp_max_attempts`/`otp_resend_cooldown_sec` | 300/5/60 | | |
| `wa_templates.*` | lihat §4.4.5 | | Template WA & variabel |
| `maintenance_mode` | false | | Mode pemeliharaan (503 terkontrol) |
| `min_app_version.buyer` / `.seller` | "1.0.0" | | Force-update (426 `APP_UPGRADE_REQUIRED`) |
| `mock_gps_policy` | `BLOCK` | `BLOCK`/`WARN` | |
| `platform_fee_percent` | 0 | 0–30 | v1 = 0 (hook untuk monetisasi, lihat §7.8) |

Setiap perubahan ditulis ke `system_settings_history` (siapa, nilai lama/baru, waktu) dan di-cache di Redis (`cfg:{key}`, TTL 60 dtk; invalidasi aktif via Pub/Sub `ch:settings` saat update; fallback baca DB bila Redis down).

---

## 4.1 MODUL A — APK Pembeli (`daridanke-buyer`)

### BUY-AUTH — Registrasi & Login Pembeli
- **BUY-AUTH-01 Registrasi + OTP WA.** *Sebagai calon pembeli, saya mendaftar dengan nomor WA dan memverifikasi OTP.*
  - AC: input nama, nomor WA, password (opsional bila memakai OTP-login; v1 = **OTP + PIN 6 digit aplikasi atau password**; gunakan password ≥8 karakter). Kirim OTP via WA; OTP 6 digit, TTL 300 dtk, maks 5 percobaan, cooldown kirim ulang 60 dtk, maks 5 permintaan/jam/nomor & 10/jam/IP. Sukses → akun `ACTIVE`, token terbit (`aud=daridanke-buyer`). Persetujuan ToS & Privasi wajib (disimpan versi & waktu).
  - EC: nomor sudah terdaftar sebagai `BUYER` → arahkan ke login; nomor terdaftar sebagai `SELLER` → boleh buat akun buyer terpisah; nomor di blacklist → `403 ACCOUNT_BLACKLISTED`; WA tidak terkirim → tawarkan kirim ulang/SMS fallback.
  - VAL: nama 2–60 karakter tanpa karakter kontrol; nomor regex `^\+?62[0-9]{8,12}$` setelah normalisasi (08… → +628…); password 8–72 karakter, tidak ada di daftar password umum.
- **BUY-AUTH-02 Login & sesi.** AC: login nomor+password → access 15 mnt + refresh 30 hari terikat `device_id`; deteksi perangkat baru → OTP ulang; maks 5 gagal/15 mnt/akun → lockout 15 mnt (progresif). Logout mencabut token family. EC: akun `SUSPENDED` → `403 ACCOUNT_SUSPENDED` dengan alasan & tanggal berakhir.
- **BUY-AUTH-03 Lupa password via OTP WA**, **ganti nomor** (OTP ke nomor lama & baru), **hapus akun** (anonimisasi; ditolak jika ada order aktif/sengketa terbuka).

### BUY-GPS — Wajib GPS & Integritas Lokasi
- **BUY-GPS-01 Blocking screen izin & GPS.** *Sebagai sistem, saya memaksa GPS aktif.*
  - AC: saat app dibuka dan setiap `resume`, cek izin `ACCESS_FINE_LOCATION` + layanan lokasi. Jika ditolak/mati → layar penuh non-dismissible dengan tombol "Aktifkan Lokasi" (membuka dialog `Settings`/izin). "Tolak permanen" → arahkan ke pengaturan aplikasi. Tidak ada akses fitur sebelum lolos. Listener perubahan status GPS: mati saat berjalan → blocking screen muncul kembali segera.
  - EC: hanya izin "perkiraan/approximate" → minta "presisi"; akurasi > 100 m → tunggu/peringatan; perangkat tanpa GPS → pesan tidak didukung.
- **BUY-GPS-02 Deteksi Mock Location / Fake GPS.**
  - AC: (1) klien membaca `Location.isMock`/`isFromMockProvider` (API 18–30) & `isMock` (API 31+); (2) deteksi aplikasi mock-provider aktif/Developer Options "mock location app" (informasi tambahan; tidak diandalkan sendiri); (3) deteksi root/emulator indikatif; (4) **Play Integrity** token ikut tiap request kritis (login, checkout, discovery awal sesi). Bila `mock_gps_policy=BLOCK`: tampil layar blokir "Matikan aplikasi lokasi palsu"; server menolak `403 MOCK_LOCATION_DETECTED` dan mencatat `gps_integrity_events`. Server juga menolak bila `location.accuracy` mencurigakan (=0 atau seragam tepat), lompatan kecepatan >200 km/jam antar-ping, atau atribut klien tidak konsisten.
  - EC: false-positive → pembeli bisa mengajukan banding via dukungan; 3 insiden mock/24 jam → flag admin & strike `MOCK_GPS`; ≥ batas → suspend.
  - VAL: lat ∈ [-90,90], lng ∈ [-180,180], `accuracy_m` ∈ [0,5000], `captured_at` tidak lebih tua dari 2 menit dan tidak di masa depan >30 dtk.
- **BUY-GPS-03 Pengiriman posisi.** Posisi dikirim sebagai parameter permintaan discovery/checkout (bukan di-stream terus-menerus). Lokasi tidak disimpan permanen kecuali alamat tersimpan & titik pesanan.

### BUY-DISC — Discovery Radius, Pencarian & Filter
- **BUY-DISC-01 Beranda: toko & produk terdekat.**
  - AC: daftar toko (`GET /buyer/discover/stores`) dan produk (`/buyer/discover/products`) memakai aturan `eligible` §3.6; kartu toko: nama, foto, jarak (km, 1 desimal), rating, status Buka/Tutup, estimasi ongkir, min order; kartu produk: foto, nama, harga/satuan, nama toko, jarak. Paginasi *keyset* (`cursor`), 20 item/halaman. Default urut jarak naik.
  - EC: tidak ada toko dalam radius → state kosong + saran perbesar radius; GPS berubah >200 m → refresh otomatis (debounce 5 dtk).
- **BUY-DISC-02 Filter radius.** AC: chip 1/3/5/10 km (sesuai `buyer_radius_options_m`, ≤ max global), disimpan lokal; diterapkan server-side.
- **BUY-DISC-03 Search & filter.** AC: pencarian nama produk/toko (`q` ≥2 karakter, `pg_trgm` + `unaccent`, toleran typo); filter: kategori (multi), harga min/max, status toko (`OPEN`/semua), rating min; urutan: jarak, harga terendah/tertinggi, terbaru, rating. Hasil tetap dibatasi aturan `eligible` (radius dua arah).
  - VAL: `min_price ≤ max_price`, ≥0; `radius_m` ∈ opsi; `limit` ≤ 50.
- **BUY-DISC-04 Detail toko & produk.** AC: info toko, jam operasional, radius layanan, ongkir, ulasan; detail produk: foto (maks 5), deskripsi, satuan, stok (indikator "Tersisa N" bila ≤5), tombol tambah keranjang. EC: produk dinonaktifkan saat dilihat → tombol nonaktif + pesan.

### BUY-CART — Keranjang
- **BUY-CART-01** Tambah/ubah/hapus item; **satu keranjang = satu toko**; menambah item toko lain → dialog "Ganti keranjang?" (konfirmasi mengosongkan).
  - AC: qty 1–99 (atau `max_qty_per_order` produk); keranjang tersimpan di server (sinkron lintas sesi); harga selalu dihitung ulang server (tidak percaya harga klien); item tak tersedia ditandai dan diblokir saat checkout.
  - VAL: `qty` integer ≥1; produk satuan `kg` mendukung kelipatan 0.5 (`qty_step` produk; disimpan sebagai `NUMERIC(10,3)`).

### BUY-CHK — Checkout COD
- **BUY-CHK-01 Pilih alamat antar & kuotasi.**
  - AC: alamat tersimpan (maks 10) atau titik GPS saat ini/pin peta + detail (nama penerima, nomor kontak, patokan, catatan); `POST /buyer/checkout/quote` mengembalikan: subtotal, ongkir (berdasar jarak & aturan toko), total, estimasi, status kelayakan (`eligible`, alasan bila tidak: `OUT_OF_RADIUS`, `STORE_CLOSED`, `BELOW_MIN_ORDER`, `COD_LIMIT_EXCEEDED`, `ITEM_UNAVAILABLE`, `COD_BLOCKED`). Quote berlaku 5 menit (`quote_id` ditandatangani/disimpan).
- **BUY-CHK-02 Buat pesanan.**
  - AC: `POST /buyer/orders` dengan header `Idempotency-Key` (UUID) wajib; metode pembayaran hanya `COD`; server mengulang seluruh validasi T1 dan menghitung ulang total (toleransi 0). Respons memuat `order_id`, `order_code` (mis. `DDK-20261202-7F3A`), status `PENDING_SELLER`, `expires_at`. Tampil layar status dengan hitung mundur. Tombol "Batalkan".
  - EC: kirim ulang dengan key sama → respons order yang sama (200, `Idempotent-Replay: true`); key sama beda payload → `422 IDEMPOTENCY_KEY_REUSED`; melebihi `max_active_orders_per_buyer` → `429 ORDER_LIMIT`; harga berubah sejak quote → `409 PRICE_CHANGED` dengan quote baru; toko tutup mendadak → `409 STORE_CLOSED`.
  - VAL: catatan ≤200 karakter, disanitasi; nomor kontak E.164; item ≤ 30 baris.
- **BUY-CHK-03 Rincian COD.** Tampilkan "Siapkan uang pas Rp X"; peringatan keselamatan & PIN.

### BUY-ORD — Pelacakan, Pembatalan, PIN
- **BUY-ORD-01 Daftar & detail pesanan** (aktif/riwayat), linimasa status dari `order_status_history`, info penjual (nomor tersembunyi sebelum ACCEPTED; sesudahnya tombol "Hubungi via WhatsApp" membuka `wa.me` — nomor tidak ditampilkan sebagai teks bila dikonfigurasi `mask_phone=true`), polling 10 dtk di layar aktif + push FCM.
- **BUY-ORD-02 Pembatalan.** Sesuai T4/T7/T13: dialog alasan (enum: `CHANGED_MIND`, `WRONG_ORDER`, `TOO_LONG`, `OTHER`) + dampak strike ditampilkan sebelum konfirmasi.
- **BUY-ORD-03 Layar PIN Serah-Terima.** Muncul saat `OUT_FOR_DELIVERY`: PIN besar + QR, hitung mundur masa berlaku, peringatan keamanan, layar tidak bisa di-screenshot (`FLAG_SECURE`). EC: PIN dibuka berulang tercatat; app ditutup → PIN diambil ulang dari server.
- **BUY-ORD-04 Konfirmasi "Pesanan diterima dengan baik"** → T15 lebih awal + ulasan.

### BUY-DSP — Komplain / Refund
- **BUY-DSP-01 Ajukan komplain** (T16/T14). AC: pilih alasan enum (`NOT_RECEIVED`, `WRONG_ITEM`, `DAMAGED`, `QUANTITY_SHORT`, `QUALITY_BAD`, `OVERCHARGED`, `OTHER`), pilih item terdampak + qty, jumlah diminta (≤ total), deskripsi 10–1000 karakter, unggah 1–5 foto (≤5 MB, jpg/png/webp) dan ≤1 video (≤30 dtk, ≤30 MB, mp4); foto wajib kecuali `NOT_RECEIVED`/`OVERCHARGED`. Hanya dalam `complaint_window_hours`; satu sengketa aktif per order.
  - EC: jendela habis → tombol hilang + pesan; upload gagal → antre ulang; konten tidak lolos validasi magic-bytes → tolak.
- **BUY-DSP-02 Pantau sengketa**: status (`OPEN`, `SELLER_RESPONDED`, `UNDER_REVIEW`, `RESOLVED_REFUND`, `RESOLVED_REJECTED`), pesan/bukti tambahan (maks 10 pesan), konfirmasi menerima refund tunai (`refund_ledger`), banding sekali ke admin senior (opsional v1.1).
- **BUY-RVW-01 Ulasan** 1–5 bintang + teks ≤500 hanya setelah `COMPLETED`/`DELIVERED_PAID`, sekali per order, dapat disembunyikan admin bila melanggar.

### BUY-PRF — Profil & Lainnya
- Alamat tersimpan (CRUD), profil, notifikasi (pengaturan), pusat bantuan, hapus akun, versi app & force-update, tema, bahasa id-ID.
- Notifikasi FCM: perubahan status, PIN siap, pengingat komplain, keputusan sengketa.

---

## 4.2 MODUL B — APK Penjual (`daridanke-seller`) & Web Mobile Penjual (paritas fitur)

> Semua fitur `SEL-*` wajib tersedia identik di APK Penjual **dan** Web Mobile (`/seller`). Perbedaan: alarm pesanan baru (APK: notifikasi prioritas tinggi + suara berulang; Web: Web Push + suara dalam tab), upload kamera (APK native; Web `<input capture>`).

### SEL-LND — Landing / Homepage Pra-Login
- **SEL-LND-01** *Sebagai calon penjual, saya melihat alasan berjualan di DariDanKe.*
  - AC: hero (headline nilai jual: "Jualan ke tetangga sekitar, antar sendiri, terima tunai"), 3–4 keunggulan (tanpa biaya langganan v1*, atur radius sendiri, pembeli sekitar, pembayaran tunai langsung), cara kerja 4 langkah, simulasi/ilustrasi radius, testimoni/statistik dinamis dari API publik (`/public/stats`), FAQ, CTA "Daftar Sekarang" & "Masuk" sticky, tautan unduh APK Penjual (Play Store) & "Gunakan versi web". Performa: LCP < 2,5 dtk di 4G, SSR/prerender (SvelteKit), SEO meta/OG, aksesibilitas WCAG AA. Mobile-first (≥320 px).
  - EC: offline → halaman statis tetap tampil (PWA cache); statistik gagal dimuat → disembunyikan (tanpa error).
  - (*sesuaikan teks dengan `platform_fee_percent`).

### SEL-AUTH — Registrasi & Login Penjual
- **SEL-AUTH-01 Registrasi bertahap (wizard 4 langkah).** (1) Nomor WA + OTP; (2) data pemilik & password; (3) data toko: nama, kategori utama, deskripsi, alamat teks, **titik koordinat di peta** (pin digeser + tombol "Gunakan lokasi saya"; di APK GPS wajib saat menetapkan titik, mock location ditolak), radius awal; (4) dokumen KYC: foto KTP, selfie memegang KTP, foto depan toko; ringkasan & persetujuan syarat mitra. Draft tersimpan; resume setelah putus.
  - AC: akhir wizard → toko `PENDING_REVIEW`, akun dapat login tapi hanya melihat status verifikasi & dapat menyiapkan produk (tidak tampil ke pembeli); notifikasi WA saat disetujui/ditolak. NIK tidak disimpan dalam bentuk teks biasa (enkripsi kolom, hanya 4 digit terakhir terlihat admin kecuali permintaan audit).
  - EC: nomor sudah jadi seller → login; satu nomor/KTP hash hanya untuk satu toko aktif (`ktp_hash` unik); titik toko di luar wilayah layanan (poligon area operasi opsional di `service_areas`) → ditolak `OUT_OF_SERVICE_AREA`; ditolak admin → alasan + ajukan ulang.
  - VAL: nama toko 3–60; slug unik otomatis; foto ≤5 MB; KTP 16 digit (checksum wilayah dasar); radius ∈ [global_min, global_max].
- **SEL-AUTH-02 Login** (JWT 15 mnt + refresh 30 hari, `role=SELLER`, `aud=daridanke-seller`/`daridanke-seller-web`); akun `BUYER` ditolak `ROLE_MISMATCH`; perangkat baru → OTP; Play Integrity di APK; lockout progresif; sesi aktif dapat dilihat/dicabut (`SEL-AUTH-03`).
- **SEL-AUTH-04** Lupa password via OTP WA; ganti nomor WA (OTP ganda); ganti password (cabut semua sesi lain).

### SEL-PRD — Manajemen Produk (CRUD)
- **SEL-PRD-01 Tambah/ubah produk.**
  - AC: field: nama, deskripsi, kategori (dari admin), harga (Rp), **satuan** (`pcs`,`kg`,`gram`,`ikat`,`porsi`,`bungkus`,`liter`,`pack`,`lusin`), stok (INT atau `track_stock=false`), `qty_step`, `min_qty`/`max_qty_per_order`, 1–5 foto (foto utama), status `ACTIVE`/`INACTIVE`; `OUT_OF_STOCK` otomatis saat stok 0 (dan tampil "Habis"). Produk baru dapat dipublikasi hanya jika toko `APPROVED`. Hapus = *soft delete* (riwayat pesanan tetap pakai snapshot).
  - EC: harga diubah saat ada order `PENDING_SELLER` → order lama memakai snapshot; stok negatif ditolak; foto >5 MB/format tidak valid ditolak; konten dilarang (daftar kata/kategori terlarang) → ditandai moderasi; produk terlarang (rokok? miras? obat keras — dikonfigurasi `prohibited_keywords` admin).
  - VAL: nama 3–100; harga 100–50.000.000; stok 0–100.000; deskripsi ≤2000.
- **SEL-PRD-02 Daftar produk** dengan pencarian, filter status, ubah stok cepat (inline), toggle aktif massal.
- **SEL-PRD-03 Impor** CSV (opsional v1.1).

### SEL-STO — Pengaturan Toko & Jangkauan
- **SEL-STO-01 Radius maksimal pengantaran.** AC: slider/angka meter dengan batas `[radius_global_min_m, radius_global_max_m]`; pratinjau lingkaran di peta; berlaku untuk order baru; validasi server.
- **SEL-STO-02 Buka/Tutup.** Toggle manual (+ opsional "tutup sementara sampai jam X"); **jam operasional** per hari (zona waktu toko); status efektif = manual AND jadwal. Auto-tutup saat 2 pesanan berturut-turut *missed* (peringatan ke penjual).
- **SEL-STO-03 Ongkir & minimum order.** Mode `FREE`, `FLAT(amount)`, `TIERED[{up_to_m, fee}]` (mis. ≤1 km Rp0, ≤3 km Rp5.000); `min_order_amount`; `estimated_prep_minutes`; ongkir dihitung server dari jarak toko→titik antar.
- **SEL-STO-04 Ubah lokasi toko** → permintaan re-approval (§3.8). Profil toko (foto, deskripsi, kontak) wajib moderasi ringan.
- **SEL-STO-05 Nomor penerima notifikasi WA** (default nomor terdaftar; nomor tambahan staf maks 2, diverifikasi OTP).

### SEL-ORD — Pesanan Masuk & Pemenuhan
- **SEL-ORD-01 Pesanan masuk real-time.** AC: push FCM prioritas tinggi + WA; layar "Pesanan Baru" dengan alarm berulang hingga ditindak; hitung mundur timeout; detail: item, catatan, total tunai yang akan diterima, jarak, titik peta pembeli (nama & alamat; nomor disamarkan sampai ACCEPTED).
- **SEL-ORD-02 Terima / Tolak** (T2/T3). Tolak: alasan enum (`OUT_OF_STOCK`,`TOO_FAR`,`STORE_BUSY`,`OTHER`). Terima gagal stok → pilih sesuaikan stok/tolak.
- **SEL-ORD-03 Siapkan → Antar** (T6, T10). "Mulai antar" butuh GPS penjual dalam radius toko (anti-spoof) & PIN diterbitkan.
- **SEL-ORD-04 Serah-terima PIN** (T11): input PIN 6 digit/scan QR, tampilkan "Terima tunai Rp X", GPS otomatis, foto bukti opsional (dapat diwajibkan oleh admin lewat `require_handover_photo`), lockout visual.
- **SEL-ORD-05 Pengantaran gagal** (T12): tombol aktif setelah penjual berada ≤ `handover_max_distance_m` dari titik antar dan menunggu ≥15 mnt; unggah foto lokasi, catatan; catatan hubungan (tombol hubungi WA tercatat).
- **SEL-ORD-06 Batal oleh penjual** (T8) dengan peringatan penalti.
- **SEL-ORD-07 Riwayat & rekap**: filter tanggal/status, total omzet tunai harian, export CSV.
- **SEL-DSP-01 Tanggapi komplain**: lihat bukti, pilih `SETUJU_REFUND` / `BANTAH` (teks + foto), konfirmasi pengembalian tunai (menandai `refund_ledger` dilunasi dengan bukti), batas waktu terlihat.
- **SEL-DASH-01 Dashboard**: pesanan hari ini, pendapatan tunai, tingkat penerimaan, rating, strike aktif, peringatan.
- **SEL-NTF-01 Pusat notifikasi** & pengaturan suara.

---

## 4.3 MODUL C — Web Admin (`/admin`, SvelteKit)

- **ADM-AUTH-01** Login email+password + **TOTP 2FA wajib**, sesi 8 jam, cookie `HttpOnly; Secure; SameSite=Strict` (token tidak di localStorage), IP allowlist opsional, CSRF token untuk mutasi, lockout.
- **ADM-DASH-01 Ringkasan**: pesanan hari ini/berjalan, GMV, tingkat batal, rata-rata waktu respons penjual, sengketa terbuka & SLA, toko menunggu approval, kegagalan WA 24 jam, insiden mock GPS.
- **ADM-STO-01 Manajemen toko**: daftar + filter status (`PENDING_REVIEW`,`ACTIVE`,`SUSPENDED`,`REJECTED`); detail KYC (gambar dilindungi, watermark admin id); **Approve / Reject (alasan wajib) / Suspend (alasan + durasi) / Aktifkan**; verifikasi permintaan ubah lokasi; performa: order, rasio terima, auto-cancel, rating, strike. Semua aksi → `admin_audit_logs`.
- **ADM-USR-01 Manajemen pembeli**: pencarian nomor/nama, riwayat order, strike, sengketa; **Suspend/Aktifkan/Blacklist** (alasan, durasi); blokir perangkat; reset strike (SUPER_ADMIN).
- **ADM-ORD-01 Monitoring pesanan**: tabel real-time (SSE/polling), filter status/toko/tanggal/kode, detail linimasa, log serah-terima (PIN attempt, GPS), tombol **batalkan paksa** (alasan, dicatat), indikator order macet (PENDING > timeout, OUT_FOR_DELIVERY overdue).
- **ADM-DSP-01 Panel mediasi sengketa**: antrean berdasar SLA; tampil bukti pembeli, bantahan penjual, log PIN/GPS/riwayat kedua pihak; keputusan `REFUND_FULL` / `REFUND_PARTIAL(nominal)` / `REJECT_COMPLAINT` / `MINTA_BUKTI_TAMBAHAN` dengan catatan wajib; penegakan refund ledger; pemicu strike otomatis.
- **ADM-WA-01 Log notifikasi WA**: status (`QUEUED`,`SENT`,`DELIVERED`,`READ`,`FAILED`), error, kirim ulang manual, filter per order/nomor; kesehatan gateway.
- **ADM-CFG-01 Pengaturan global** (§4.0) dengan validasi rentang, riwayat perubahan, rollback satu klik.
- **ADM-CFG-02 Template WA**: kelola template (nama, bahasa, variabel `{{1}}…`, status persetujuan Meta, pratinjau), uji kirim ke nomor admin.
- **ADM-CAT-01 Kategori produk**: hierarki 2 level, ikon, urutan, aktif/nonaktif, `prohibited` flag; tidak boleh hapus kategori berisi produk (nonaktifkan).
- **ADM-ACC-01 Kelola admin** (SUPER_ADMIN): buat/nonaktifkan, role, reset 2FA. **ADM-AUD-01 Audit log** (read-only, ekspor). **ADM-ANN-01 Pengumuman** (banner in-app) opsional.
- **ADM-REP-01 Laporan**: ekspor CSV transaksi, performa toko, pembatalan.

---

## 4.4 MODUL D — Sistem & Worker (Rust)

### SYS-01 Auto-Cancel Worker
- Loop tiap 5 dtk: `SELECT … FROM jobs WHERE run_at <= now() AND status='PENDING' ORDER BY run_at FOR UPDATE SKIP LOCKED LIMIT 50`. Handler idempoten: memeriksa status order terkini sebelum bertindak (jika sudah berubah → job `SKIPPED`).
- Job types: `AUTO_CANCEL_SELLER_TIMEOUT`, `SELLER_REMINDER_1/2`, `AUTO_CANCEL_NOT_DISPATCHED`, `OUT_FOR_DELIVERY_OVERDUE` (flag ke admin + notifikasi), `COMPLETE_ORDER`, `DISPUTE_SELLER_DEADLINE` (anggap setuju), `DISPUTE_ADMIN_SLA_ALERT`, `REFUND_SETTLEMENT_CHECK`, `PURGE_EXPIRED_OTP`, `PURGE_EXPIRED_TOKENS`, `RELEASE_COD_BAN`, `STRIKE_DECAY`.
- Retry eksponensial (maks 8×), *dead-letter* ke `status='FAILED'` + alert.
- **Pengecualian adil (G8):** bila notifikasi order baru ke penjual berstatus `FAILED` oleh sebab platform (bukan penjual) dan `seller.last_seen` < 60 dtk sebelum, timer diperpanjang sekali (+5 mnt) dan admin dinotifikasi; auto-cancel akibat ini **tidak** memberi strike seller (flag `cancel_reason=PLATFORM_NOTIFY_FAILURE`).

### SYS-02 WhatsApp Gateway & Outbox
- Tabel `notification_outbox` (channel `WHATSAPP`/`FCM`/`SMS`); worker mengirim via WhatsApp Cloud API `POST /{phone_number_id}/messages` (template), mencatat `provider_message_id`; **webhook** `GET/POST /webhooks/whatsapp` (verifikasi `hub.verify_token`; validasi `X-Hub-Signature-256` HMAC-SHA256 dengan app secret, compare constant-time) memperbarui status `delivered/read/failed`.
- Pesan masuk dari penjual (balasan "1 = Terima / 2 = Tolak" **tidak** dijadikan aksi otomatis — demi keamanan, aksi hanya lewat app/web terautentikasi; balasan diarahkan dengan pesan bantuan + tautan).
- Template standar (dapat diedit admin; variabel Meta `{{n}}`):
  - `order_baru_penjual`: "Pesanan baru *{{1}}* dari {{2}}. {{3}} item, total tunai Rp{{4}}. Jarak {{5}} km. Buka: {{6}}. Respon sebelum {{7}}." (`{{6}}` = `https://app.daridanke.id/o/{short_code}` — wajib login)
  - `pengingat_pesanan`, `pesanan_dibatalkan_penjual`, `otp_verifikasi` (kategori Authentication), `toko_disetujui`, `toko_ditolak`, `komplain_baru_penjual`, `keputusan_sengketa`.
- Pembeli menerima kabar lewat FCM (utama) dan WA (opsional, `buyer_wa_notify`).
- Isi pesan tidak memuat PIN, token, atau nomor pembeli.

### SYS-03 Geolocation Engine
- Fungsi SQL/Repository: `discover_stores(point, filter_m, filters, cursor)`, `distance_m(store, point)`, `compute_delivery_fee(store, distance)`; memakai indeks GiST pada `stores.location`. Pembulatan jarak ke atas pada 10 m. Validasi koordinat berada di Indonesia (bounding box) kecuali `settings.allow_non_id=true`.

### SYS-04 Penalti & Reputasi
- Strike dibuat transaksional pada transisi terkait (T7, T8, T9, T12, T18, T19, refund default); `strike_decay` 90 hari; efek otomatis: buyer ≥3 strike/30 hari → `cod_blocked_until = now+7d`; ≥5 → `SUSPENDED` (review admin); seller: rasio auto-cancel/penolakan >30% (min 10 order/14 hari) → turun peringkat discovery; ≥3 strike seller/30 hari → peringatan; ≥5 → suspend otomatis & review admin.
- Skor kepercayaan buyer `trust_tier`: `NEW` → `REGULAR` (≥5 order selesai tanpa strike) → `TRUSTED` (≥20 & rating baik); mempengaruhi batas COD.

### SYS-05 Housekeeping
- Hapus OTP/token kedaluwarsa, arsip log >12 bulan, hapus media draft yatim >7 hari, backup harian, retensi bukti sengketa 24 bulan.

---

# 5. Spesifikasi Database Schema PostgreSQL (DDL & ERD)

## 5.1 ERD (ringkas)

```mermaid
erDiagram
  users ||--o{ devices : has
  users ||--o{ refresh_tokens : has
  users ||--o| buyer_profiles : is
  users ||--o{ buyer_addresses : saves
  users ||--o| stores : owns
  stores ||--o{ store_hours : has
  stores ||--o{ store_documents : kyc
  stores ||--o{ products : sells
  categories ||--o{ products : groups
  products ||--o{ product_images : has
  users ||--o| carts : has
  carts ||--o{ cart_items : has
  users ||--o{ orders : places
  stores ||--o{ orders : receives
  orders ||--|{ order_items : contains
  orders ||--o{ order_status_history : logs
  orders ||--o| order_handovers : pin
  orders ||--o| disputes : may_have
  disputes ||--o{ dispute_evidence : has
  disputes ||--o{ dispute_messages : has
  disputes ||--o| refund_ledger : settles
  orders ||--o| reviews : gets
  users ||--o{ strikes : receives
  orders ||--o{ notification_outbox : triggers
```

## 5.2 DDL Lengkap

```sql
-- ===== Ekstensi =====
CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS unaccent;
CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- ===== Enum =====
CREATE TYPE user_role        AS ENUM ('BUYER','SELLER','ADMIN');
CREATE TYPE admin_role       AS ENUM ('SUPER_ADMIN','OPS_ADMIN','DISPUTE_MEDIATOR','SUPPORT_VIEWER');
CREATE TYPE account_status   AS ENUM ('PENDING_VERIFICATION','ACTIVE','SUSPENDED','BLACKLISTED','DELETED');
CREATE TYPE trust_tier       AS ENUM ('NEW','REGULAR','TRUSTED');
CREATE TYPE store_status     AS ENUM ('DRAFT','PENDING_REVIEW','ACTIVE','REJECTED','SUSPENDED');
CREATE TYPE delivery_fee_mode AS ENUM ('FREE','FLAT','TIERED');
CREATE TYPE product_status   AS ENUM ('ACTIVE','INACTIVE');
CREATE TYPE unit_type        AS ENUM ('pcs','kg','gram','ikat','porsi','bungkus','liter','pack','lusin');
CREATE TYPE order_status     AS ENUM ('PENDING_SELLER','ACCEPTED','PREPARING','OUT_FOR_DELIVERY','DELIVERED_PAID','COMPLETED',
                                      'REJECTED_BY_SELLER','CANCELLED_BY_BUYER','CANCELLED_BY_SELLER','AUTO_CANCELLED','DELIVERY_FAILED',
                                      'DISPUTED','REFUNDED');
CREATE TYPE actor_type       AS ENUM ('BUYER','SELLER','ADMIN','SYSTEM');
CREATE TYPE dispute_status   AS ENUM ('OPEN','SELLER_RESPONDED','UNDER_REVIEW','RESOLVED_REFUND','RESOLVED_REJECTED','RESOLVED_DELIVERY_FAILED');
CREATE TYPE dispute_reason   AS ENUM ('NOT_RECEIVED','WRONG_ITEM','DAMAGED','QUANTITY_SHORT','QUALITY_BAD','OVERCHARGED','DELIVERY_FAILED_CONTEST','OTHER');
CREATE TYPE refund_status    AS ENUM ('PENDING','SELLER_CLAIMS_PAID','CONFIRMED_BY_BUYER','FORCED_BY_ADMIN','DEFAULTED');
CREATE TYPE notif_channel    AS ENUM ('WHATSAPP','FCM','SMS');
CREATE TYPE notif_status     AS ENUM ('QUEUED','SENDING','SENT','DELIVERED','READ','FAILED','CANCELLED');
CREATE TYPE job_status       AS ENUM ('PENDING','RUNNING','DONE','SKIPPED','FAILED');
CREATE TYPE strike_target    AS ENUM ('BUYER','SELLER');
CREATE TYPE otp_purpose      AS ENUM ('REGISTER','LOGIN_NEW_DEVICE','RESET_PASSWORD','CHANGE_PHONE','ADD_STAFF_PHONE');

-- ===== Util =====
CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN NEW.updated_at = now(); RETURN NEW; END; $$ LANGUAGE plpgsql;

-- ===== Pengguna =====
CREATE TABLE users (
  id               UUID PRIMARY KEY,
  role             user_role NOT NULL,
  admin_role       admin_role,
  phone_e164       TEXT,
  email            CITEXT,
  password_hash    TEXT NOT NULL,                 -- argon2id
  full_name        TEXT NOT NULL CHECK (char_length(full_name) BETWEEN 2 AND 60),
  status           account_status NOT NULL DEFAULT 'PENDING_VERIFICATION',
  status_reason    TEXT,
  status_until     TIMESTAMPTZ,
  phone_verified_at TIMESTAMPTZ,
  totp_secret_enc  BYTEA,                         -- khusus ADMIN, terenkripsi
  totp_enabled     BOOLEAN NOT NULL DEFAULT false,
  tos_version      TEXT,
  tos_accepted_at  TIMESTAMPTZ,
  failed_login_count INT NOT NULL DEFAULT 0,
  locked_until     TIMESTAMPTZ,
  last_login_at    TIMESTAMPTZ,
  deleted_at       TIMESTAMPTZ,
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT users_phone_fmt CHECK (phone_e164 IS NULL OR phone_e164 ~ '^\+62[0-9]{8,12}$'),
  CONSTRAINT users_admin_fields CHECK ((role='ADMIN' AND admin_role IS NOT NULL AND email IS NOT NULL)
                                    OR (role<>'ADMIN' AND admin_role IS NULL AND phone_e164 IS NOT NULL))
);
CREATE UNIQUE INDEX users_phone_role_uq ON users (phone_e164, role) WHERE phone_e164 IS NOT NULL AND deleted_at IS NULL;
CREATE UNIQUE INDEX users_email_uq ON users (email) WHERE email IS NOT NULL;
CREATE INDEX users_status_idx ON users (role, status);
CREATE TRIGGER users_upd BEFORE UPDATE ON users FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE devices (
  id            UUID PRIMARY KEY,
  user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  device_fingerprint TEXT NOT NULL,                -- hash (install id + atribut)
  platform      TEXT NOT NULL CHECK (platform IN ('android','web')),
  app_pkg       TEXT NOT NULL,                     -- com.daridanke.buyer | com.daridanke.seller | web-seller | web-admin
  app_version   TEXT,
  fcm_token     TEXT,
  integrity_level TEXT,                            -- hasil Play Integrity terakhir
  is_blocked    BOOLEAN NOT NULL DEFAULT false,
  first_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  last_seen_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (user_id, device_fingerprint)
);
CREATE INDEX devices_fp_idx ON devices (device_fingerprint);

CREATE TABLE refresh_tokens (
  id           UUID PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  device_id    UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
  family_id    UUID NOT NULL,
  token_hash   BYTEA NOT NULL UNIQUE,              -- sha256
  audience     TEXT NOT NULL,
  expires_at   TIMESTAMPTZ NOT NULL,
  used_at      TIMESTAMPTZ,
  revoked_at   TIMESTAMPTZ,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX refresh_family_idx ON refresh_tokens (family_id);
CREATE INDEX refresh_user_idx ON refresh_tokens (user_id) WHERE revoked_at IS NULL;

CREATE TABLE otp_requests (
  id           UUID PRIMARY KEY,
  phone_e164   TEXT NOT NULL,
  role         user_role NOT NULL,
  purpose      otp_purpose NOT NULL,
  code_hash    BYTEA NOT NULL,                     -- HMAC-SHA256(code, server_secret)
  attempts     INT NOT NULL DEFAULT 0,
  expires_at   TIMESTAMPTZ NOT NULL,
  consumed_at  TIMESTAMPTZ,
  ip           INET,
  device_fingerprint TEXT,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX otp_phone_idx ON otp_requests (phone_e164, created_at DESC);

CREATE TABLE buyer_profiles (
  user_id        UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  trust          trust_tier NOT NULL DEFAULT 'NEW',
  completed_orders INT NOT NULL DEFAULT 0,
  cod_blocked_until TIMESTAMPTZ,
  avg_rating     NUMERIC(3,2),
  wa_notify      BOOLEAN NOT NULL DEFAULT false
);

CREATE TABLE buyer_addresses (
  id           UUID PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  label        TEXT NOT NULL,
  recipient_name TEXT NOT NULL,
  recipient_phone TEXT NOT NULL CHECK (recipient_phone ~ '^\+62[0-9]{8,12}$'),
  address_text TEXT NOT NULL CHECK (char_length(address_text) BETWEEN 5 AND 300),
  landmark     TEXT,
  location     GEOGRAPHY(Point,4326) NOT NULL,
  is_default   BOOLEAN NOT NULL DEFAULT false,
  deleted_at   TIMESTAMPTZ,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX buyer_addr_user_idx ON buyer_addresses (user_id) WHERE deleted_at IS NULL;

-- ===== Toko =====
CREATE TABLE stores (
  id            UUID PRIMARY KEY,
  owner_id      UUID NOT NULL UNIQUE REFERENCES users(id),
  name          TEXT NOT NULL CHECK (char_length(name) BETWEEN 3 AND 60),
  slug          TEXT NOT NULL UNIQUE,
  description   TEXT CHECK (char_length(description) <= 1000),
  address_text  TEXT NOT NULL,
  location      GEOGRAPHY(Point,4326) NOT NULL,
  location_changed_at TIMESTAMPTZ,
  pending_location GEOGRAPHY(Point,4326),          -- menunggu re-approval
  delivery_radius_m INT NOT NULL CHECK (delivery_radius_m BETWEEN 100 AND 50000),
  is_open_manual BOOLEAN NOT NULL DEFAULT false,
  closed_until   TIMESTAMPTZ,
  status        store_status NOT NULL DEFAULT 'DRAFT',
  status_reason TEXT,
  approved_by   UUID REFERENCES users(id),
  approved_at   TIMESTAMPTZ,
  fee_mode      delivery_fee_mode NOT NULL DEFAULT 'FREE',
  fee_flat      BIGINT NOT NULL DEFAULT 0 CHECK (fee_flat >= 0),
  fee_tiers     JSONB,                             -- [{"up_to_m":1000,"fee":0},...]
  min_order_amount BIGINT NOT NULL DEFAULT 0 CHECK (min_order_amount >= 0),
  est_prep_minutes INT NOT NULL DEFAULT 15,
  cover_media_id UUID,
  timezone      TEXT NOT NULL DEFAULT 'Asia/Jakarta',
  rating_avg    NUMERIC(3,2),
  rating_count  INT NOT NULL DEFAULT 0,
  accept_rate_30d NUMERIC(5,2),
  last_seen_at  TIMESTAMPTZ,                       -- heartbeat app penjual
  ktp_hash      BYTEA UNIQUE,                      -- sha256(nik+pepper)
  ktp_last4     TEXT,
  ktp_enc       BYTEA,                             -- NIK terenkripsi AES-GCM
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT fee_tiers_chk CHECK (fee_mode <> 'TIERED' OR fee_tiers IS NOT NULL)
);
CREATE INDEX stores_loc_gix ON stores USING GIST (location);
CREATE INDEX stores_active_idx ON stores (status) WHERE status='ACTIVE';
CREATE INDEX stores_name_trgm ON stores USING GIN (name gin_trgm_ops);
CREATE TRIGGER stores_upd BEFORE UPDATE ON stores FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE store_hours (
  store_id   UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
  weekday    SMALLINT NOT NULL CHECK (weekday BETWEEN 0 AND 6),  -- 0=Senin
  open_time  TIME NOT NULL,
  close_time TIME NOT NULL,
  PRIMARY KEY (store_id, weekday, open_time)
);

CREATE TABLE media_files (
  id          UUID PRIMARY KEY,
  owner_id    UUID NOT NULL REFERENCES users(id),
  purpose     TEXT NOT NULL CHECK (purpose IN ('KTP','SELFIE','STORE','PRODUCT','DISPUTE_PHOTO','DISPUTE_VIDEO','HANDOVER','DELIVERY_FAIL','AVATAR')),
  object_key  TEXT NOT NULL UNIQUE,
  mime_type   TEXT NOT NULL,
  size_bytes  BIGINT NOT NULL CHECK (size_bytes > 0),
  sha256      BYTEA,
  is_private  BOOLEAN NOT NULL DEFAULT true,       -- KTP/selfie/bukti = akses via signed URL berumur pendek
  verified_at TIMESTAMPTZ,                         -- lolos cek magic-bytes
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE store_documents (
  id        UUID PRIMARY KEY,
  store_id  UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
  doc_type  TEXT NOT NULL CHECK (doc_type IN ('KTP','SELFIE_KTP','STORE_FRONT')),
  media_id  UUID NOT NULL REFERENCES media_files(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE service_areas (                       -- opsional: poligon wilayah operasi
  id UUID PRIMARY KEY, name TEXT NOT NULL, area GEOGRAPHY(MultiPolygon,4326) NOT NULL, is_active BOOLEAN NOT NULL DEFAULT true
);
CREATE INDEX service_areas_gix ON service_areas USING GIST (area);

-- ===== Katalog =====
CREATE TABLE categories (
  id         UUID PRIMARY KEY,
  parent_id  UUID REFERENCES categories(id),
  name       TEXT NOT NULL,
  slug       TEXT NOT NULL UNIQUE,
  icon       TEXT,
  sort_order INT NOT NULL DEFAULT 0,
  is_active  BOOLEAN NOT NULL DEFAULT true,
  is_prohibited BOOLEAN NOT NULL DEFAULT false
);

CREATE TABLE products (
  id          UUID PRIMARY KEY,
  store_id    UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
  category_id UUID NOT NULL REFERENCES categories(id),
  name        TEXT NOT NULL CHECK (char_length(name) BETWEEN 3 AND 100),
  description TEXT CHECK (char_length(description) <= 2000),
  price       BIGINT NOT NULL CHECK (price BETWEEN 100 AND 50000000),
  unit        unit_type NOT NULL,
  qty_step    NUMERIC(6,3) NOT NULL DEFAULT 1 CHECK (qty_step > 0),
  min_qty     NUMERIC(8,3) NOT NULL DEFAULT 1,
  max_qty_per_order NUMERIC(8,3),
  track_stock BOOLEAN NOT NULL DEFAULT true,
  stock       NUMERIC(10,3) NOT NULL DEFAULT 0 CHECK (stock >= 0),
  status      product_status NOT NULL DEFAULT 'ACTIVE',
  moderation_flag BOOLEAN NOT NULL DEFAULT false,
  deleted_at  TIMESTAMPTZ,
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX products_store_idx ON products (store_id) WHERE deleted_at IS NULL;
CREATE INDEX products_cat_idx   ON products (category_id) WHERE deleted_at IS NULL AND status='ACTIVE';
CREATE INDEX products_name_trgm ON products USING GIN (name gin_trgm_ops);
CREATE TRIGGER products_upd BEFORE UPDATE ON products FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE product_images (
  id UUID PRIMARY KEY, product_id UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
  media_id UUID NOT NULL REFERENCES media_files(id), sort_order SMALLINT NOT NULL DEFAULT 0,
  CHECK (sort_order BETWEEN 0 AND 4)
);

-- ===== Keranjang =====
CREATE TABLE carts (
  id UUID PRIMARY KEY, buyer_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
  store_id UUID REFERENCES stores(id), updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE cart_items (
  cart_id UUID NOT NULL REFERENCES carts(id) ON DELETE CASCADE,
  product_id UUID NOT NULL REFERENCES products(id),
  qty NUMERIC(8,3) NOT NULL CHECK (qty > 0),
  note TEXT CHECK (char_length(note) <= 100),
  PRIMARY KEY (cart_id, product_id)
);

-- ===== Pesanan =====
CREATE SEQUENCE order_code_seq;
CREATE TABLE orders (
  id               UUID PRIMARY KEY,
  order_code       TEXT NOT NULL UNIQUE,           -- DDK-YYYYMMDD-XXXX (acak, bukan berurutan)
  short_code       TEXT NOT NULL UNIQUE,           -- untuk deep link /o/{short_code}
  buyer_id         UUID NOT NULL REFERENCES users(id),
  store_id         UUID NOT NULL REFERENCES stores(id),
  status           order_status NOT NULL DEFAULT 'PENDING_SELLER',
  version          INT NOT NULL DEFAULT 1,
  payment_method   TEXT NOT NULL DEFAULT 'COD' CHECK (payment_method = 'COD'),
  subtotal_amount  BIGINT NOT NULL CHECK (subtotal_amount >= 0),
  delivery_fee     BIGINT NOT NULL CHECK (delivery_fee >= 0),
  platform_fee     BIGINT NOT NULL DEFAULT 0 CHECK (platform_fee >= 0),
  total_amount     BIGINT NOT NULL CHECK (total_amount = subtotal_amount + delivery_fee),
  -- snapshot alamat & lokasi
  recipient_name   TEXT NOT NULL,
  recipient_phone  TEXT NOT NULL,
  address_text     TEXT NOT NULL,
  landmark         TEXT,
  delivery_point   GEOGRAPHY(Point,4326) NOT NULL,
  buyer_gps_point  GEOGRAPHY(Point,4326) NOT NULL,
  store_point_snapshot GEOGRAPHY(Point,4326) NOT NULL,
  store_radius_snapshot_m INT NOT NULL,
  distance_m       INT NOT NULL CHECK (distance_m >= 0),
  buyer_note       TEXT CHECK (char_length(buyer_note) <= 200),
  idempotency_key  UUID NOT NULL,
  expires_at       TIMESTAMPTZ,                    -- batas respons penjual
  dispatch_deadline_at TIMESTAMPTZ,
  accepted_at TIMESTAMPTZ, preparing_at TIMESTAMPTZ, dispatched_at TIMESTAMPTZ,
  delivered_at TIMESTAMPTZ, completed_at TIMESTAMPTZ, cancelled_at TIMESTAMPTZ,
  complaint_deadline_at TIMESTAMPTZ,
  cancel_reason    TEXT,
  cancelled_by     actor_type,
  seller_phone_revealed BOOLEAN NOT NULL DEFAULT false,
  buyer_integrity_ok BOOLEAN NOT NULL DEFAULT true,
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (buyer_id, idempotency_key)
);
CREATE INDEX orders_buyer_idx  ON orders (buyer_id, created_at DESC);
CREATE INDEX orders_store_idx  ON orders (store_id, status, created_at DESC);
CREATE INDEX orders_status_idx ON orders (status) WHERE status IN ('PENDING_SELLER','ACCEPTED','PREPARING','OUT_FOR_DELIVERY','DISPUTED');
CREATE TRIGGER orders_upd BEFORE UPDATE ON orders FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE order_items (
  id            UUID PRIMARY KEY,
  order_id      UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  product_id    UUID NOT NULL REFERENCES products(id),
  product_name  TEXT NOT NULL,                      -- snapshot
  unit          unit_type NOT NULL,
  unit_price    BIGINT NOT NULL CHECK (unit_price > 0),
  qty           NUMERIC(8,3) NOT NULL CHECK (qty > 0),
  line_total    BIGINT NOT NULL CHECK (line_total >= 0),
  note          TEXT,
  stock_deducted BOOLEAN NOT NULL DEFAULT false
);
CREATE INDEX order_items_order_idx ON order_items (order_id);

CREATE TABLE order_status_history (
  id          BIGSERIAL PRIMARY KEY,
  order_id    UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  from_status order_status,
  to_status   order_status NOT NULL,
  actor       actor_type NOT NULL,
  actor_id    UUID,
  reason      TEXT,
  meta        JSONB NOT NULL DEFAULT '{}',          -- gps, integrity, ip, device
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX osh_order_idx ON order_status_history (order_id, id);

-- Validasi transisi di level DB (pertahanan berlapis)
CREATE OR REPLACE FUNCTION enforce_order_transition() RETURNS trigger AS $$
DECLARE ok BOOLEAN;
BEGIN
  IF NEW.status = OLD.status THEN RETURN NEW; END IF;
  ok := (OLD.status, NEW.status) IN (
    ('PENDING_SELLER','ACCEPTED'),('PENDING_SELLER','REJECTED_BY_SELLER'),('PENDING_SELLER','CANCELLED_BY_BUYER'),('PENDING_SELLER','AUTO_CANCELLED'),
    ('ACCEPTED','PREPARING'),('ACCEPTED','CANCELLED_BY_BUYER'),('ACCEPTED','CANCELLED_BY_SELLER'),('ACCEPTED','AUTO_CANCELLED'),
    ('PREPARING','OUT_FOR_DELIVERY'),('PREPARING','CANCELLED_BY_BUYER'),('PREPARING','CANCELLED_BY_SELLER'),('PREPARING','AUTO_CANCELLED'),
    ('OUT_FOR_DELIVERY','DELIVERED_PAID'),('OUT_FOR_DELIVERY','DELIVERY_FAILED'),('OUT_FOR_DELIVERY','CANCELLED_BY_BUYER'),('OUT_FOR_DELIVERY','DISPUTED'),
    ('DELIVERED_PAID','COMPLETED'),('DELIVERED_PAID','DISPUTED'),
    ('DISPUTED','REFUNDED'),('DISPUTED','COMPLETED'),('DISPUTED','DELIVERY_FAILED'),
    ('DELIVERY_FAILED','DISPUTED')
  );
  IF NOT ok THEN RAISE EXCEPTION 'INVALID_STATE_TRANSITION % -> %', OLD.status, NEW.status USING ERRCODE='P0001'; END IF;
  NEW.version := OLD.version + 1;
  RETURN NEW;
END; $$ LANGUAGE plpgsql;
CREATE TRIGGER orders_transition BEFORE UPDATE OF status ON orders FOR EACH ROW EXECUTE FUNCTION enforce_order_transition();
-- Catatan: ('DELIVERY_FAILED','DISPUTED') = pembeli menyanggah dalam 24 jam (lihat T12); T19 mengembalikan ke DELIVERY_FAILED.

CREATE TABLE order_handovers (
  order_id      UUID PRIMARY KEY REFERENCES orders(id) ON DELETE CASCADE,
  pin_hash      TEXT NOT NULL,                      -- argon2id
  pin_encrypted BYTEA NOT NULL,                     -- AES-GCM, agar dapat ditampilkan ulang ke pembeli
  expires_at    TIMESTAMPTZ NOT NULL,
  attempts      INT NOT NULL DEFAULT 0,
  locked_until  TIMESTAMPTZ,
  reissue_count INT NOT NULL DEFAULT 0,
  verified_at   TIMESTAMPTZ,
  seller_gps    GEOGRAPHY(Point,4326),
  seller_distance_m INT,
  photo_media_id UUID REFERENCES media_files(id),
  override_reason TEXT,
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE order_delivery_failures (
  order_id UUID PRIMARY KEY REFERENCES orders(id) ON DELETE CASCADE,
  seller_gps GEOGRAPHY(Point,4326) NOT NULL, distance_m INT NOT NULL,
  waited_minutes INT NOT NULL, note TEXT, photo_media_id UUID REFERENCES media_files(id),
  contact_attempts INT NOT NULL DEFAULT 0, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE order_messages (                       -- chat order terbatas, tanpa lampiran nomor
  id BIGSERIAL PRIMARY KEY, order_id UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  sender_id UUID NOT NULL REFERENCES users(id), body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 300),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===== Sengketa & Refund =====
CREATE TABLE disputes (
  id           UUID PRIMARY KEY,
  order_id     UUID NOT NULL REFERENCES orders(id),
  opened_by    UUID NOT NULL REFERENCES users(id),
  reason       dispute_reason NOT NULL,
  description  TEXT NOT NULL CHECK (char_length(description) BETWEEN 10 AND 1000),
  requested_amount BIGINT NOT NULL CHECK (requested_amount >= 0),
  items        JSONB,                               -- [{order_item_id, qty}]
  status       dispute_status NOT NULL DEFAULT 'OPEN',
  seller_deadline_at TIMESTAMPTZ NOT NULL,
  admin_sla_at TIMESTAMPTZ,
  decision     TEXT CHECK (decision IN ('REFUND_FULL','REFUND_PARTIAL','REJECT_COMPLAINT','DELIVERY_FAILED_UPHELD')),
  decision_amount BIGINT CHECK (decision_amount >= 0),
  return_required BOOLEAN NOT NULL DEFAULT false,
  decided_by   UUID REFERENCES users(id),
  decision_note TEXT,
  decided_at   TIMESTAMPTZ,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT dispute_amount_chk CHECK (decision <> 'REFUND_PARTIAL' OR decision_amount IS NOT NULL)
);
CREATE UNIQUE INDEX disputes_one_open_uq ON disputes (order_id) WHERE status IN ('OPEN','SELLER_RESPONDED','UNDER_REVIEW');
CREATE INDEX disputes_queue_idx ON disputes (status, admin_sla_at);

CREATE TABLE dispute_evidence (
  id UUID PRIMARY KEY, dispute_id UUID NOT NULL REFERENCES disputes(id) ON DELETE CASCADE,
  submitted_by UUID NOT NULL REFERENCES users(id), media_id UUID NOT NULL REFERENCES media_files(id),
  side actor_type NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE dispute_messages (
  id BIGSERIAL PRIMARY KEY, dispute_id UUID NOT NULL REFERENCES disputes(id) ON DELETE CASCADE,
  sender_id UUID NOT NULL REFERENCES users(id), sender_role actor_type NOT NULL,
  body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 1000), created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE refund_ledger (
  id UUID PRIMARY KEY, dispute_id UUID NOT NULL UNIQUE REFERENCES disputes(id),
  order_id UUID NOT NULL REFERENCES orders(id), buyer_id UUID NOT NULL REFERENCES users(id), store_id UUID NOT NULL REFERENCES stores(id),
  amount BIGINT NOT NULL CHECK (amount > 0), status refund_status NOT NULL DEFAULT 'PENDING',
  due_at TIMESTAMPTZ NOT NULL, seller_proof_media_id UUID REFERENCES media_files(id),
  settled_at TIMESTAMPTZ, note TEXT, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX refund_open_idx ON refund_ledger (status, due_at) WHERE status IN ('PENDING','SELLER_CLAIMS_PAID');

CREATE TABLE reviews (
  id UUID PRIMARY KEY, order_id UUID NOT NULL UNIQUE REFERENCES orders(id),
  buyer_id UUID NOT NULL REFERENCES users(id), store_id UUID NOT NULL REFERENCES stores(id),
  rating SMALLINT NOT NULL CHECK (rating BETWEEN 1 AND 5), comment TEXT CHECK (char_length(comment) <= 500),
  is_hidden BOOLEAN NOT NULL DEFAULT false, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===== Anti-fraud =====
CREATE TABLE strikes (
  id UUID PRIMARY KEY, target strike_target NOT NULL, user_id UUID NOT NULL REFERENCES users(id),
  order_id UUID REFERENCES orders(id),
  code TEXT NOT NULL,   -- BUYER_LATE_CANCEL, BUYER_NO_SHOW, BUYER_FALSE_CLAIM, MOCK_GPS, SELLER_CANCEL, SELLER_AUTO_CANCEL, SELLER_REFUND_DEFAULT, ...
  points SMALLINT NOT NULL DEFAULT 1, note TEXT,
  expires_at TIMESTAMPTZ NOT NULL, created_by actor_type NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX strikes_user_idx ON strikes (user_id, expires_at);

CREATE TABLE blacklists (
  id UUID PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('PHONE','DEVICE','KTP_HASH','IP')),
  value_hash BYTEA NOT NULL, reason TEXT NOT NULL, created_by UUID REFERENCES users(id),
  expires_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (kind, value_hash)
);

CREATE TABLE gps_integrity_events (
  id BIGSERIAL PRIMARY KEY, user_id UUID REFERENCES users(id), device_id UUID REFERENCES devices(id),
  event TEXT NOT NULL,  -- MOCK_FLAG, INTEGRITY_FAIL, IMPOSSIBLE_SPEED, ACCURACY_ANOMALY, ADDRESS_MISMATCH
  point GEOGRAPHY(Point,4326), accuracy_m REAL, detail JSONB, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX gie_user_idx ON gps_integrity_events (user_id, created_at DESC);

CREATE TABLE idempotency_keys (
  key UUID NOT NULL, user_id UUID NOT NULL, endpoint TEXT NOT NULL, request_hash BYTEA NOT NULL,
  response_status SMALLINT, response_body JSONB, created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, endpoint, key)
);

-- rate limit dipindah ke Redis (§1.5); tabel rate_limit_counters tidak dipakai.
-- ===== Notifikasi & Job =====
CREATE TABLE wa_templates (
  name TEXT PRIMARY KEY, language TEXT NOT NULL DEFAULT 'id', category TEXT NOT NULL CHECK (category IN ('UTILITY','AUTHENTICATION','MARKETING')),
  body_preview TEXT NOT NULL, variables JSONB NOT NULL, meta_status TEXT NOT NULL DEFAULT 'PENDING', is_active BOOLEAN NOT NULL DEFAULT true,
  updated_by UUID REFERENCES users(id), updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE notification_outbox (
  id UUID PRIMARY KEY, channel notif_channel NOT NULL, to_user_id UUID REFERENCES users(id), to_address TEXT NOT NULL,
  order_id UUID REFERENCES orders(id), template TEXT NOT NULL, params JSONB NOT NULL,
  status notif_status NOT NULL DEFAULT 'QUEUED', attempts INT NOT NULL DEFAULT 0, next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  provider_message_id TEXT, error_code TEXT, error_detail TEXT,
  sent_at TIMESTAMPTZ, delivered_at TIMESTAMPTZ, read_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX outbox_due_idx ON notification_outbox (next_attempt_at) WHERE status IN ('QUEUED','FAILED') AND attempts < 8;
CREATE INDEX outbox_msgid_idx ON notification_outbox (provider_message_id);

CREATE TABLE jobs (
  id UUID PRIMARY KEY, job_type TEXT NOT NULL, run_at TIMESTAMPTZ NOT NULL,
  payload JSONB NOT NULL, dedupe_key TEXT UNIQUE, status job_status NOT NULL DEFAULT 'PENDING',
  attempts INT NOT NULL DEFAULT 0, last_error TEXT, locked_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX jobs_due_idx ON jobs (run_at) WHERE status='PENDING';

-- ===== Admin, Pengaturan, Audit =====
CREATE TABLE system_settings (
  key TEXT PRIMARY KEY, value JSONB NOT NULL, description TEXT, updated_by UUID REFERENCES users(id), updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE system_settings_history (
  id BIGSERIAL PRIMARY KEY, key TEXT NOT NULL, old_value JSONB, new_value JSONB NOT NULL, changed_by UUID NOT NULL REFERENCES users(id), changed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE admin_audit_logs (
  id BIGSERIAL PRIMARY KEY, admin_id UUID NOT NULL REFERENCES users(id), action TEXT NOT NULL,
  target_type TEXT NOT NULL, target_id TEXT NOT NULL, before JSONB, after JSONB, reason TEXT, ip INET,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- Append-only: cabut UPDATE/DELETE
REVOKE UPDATE, DELETE ON admin_audit_logs, order_status_history, system_settings_history FROM PUBLIC;
```

## 5.3 Query Spasial Kunci

```sql
-- Discovery toko (aturan eligible dua arah). $1=lng, $2=lat, $3=filter_m, $4=global_max_m
WITH me AS (SELECT ST_SetSRID(ST_MakePoint($1,$2),4326)::geography AS p)
SELECT s.id, s.name, ST_Distance(s.location, me.p)::int AS distance_m
FROM stores s, me
WHERE s.status='ACTIVE'
  AND ST_DWithin(s.location, me.p, LEAST($3, $4))                       -- filter pembeli (menggunakan GiST)
  AND ST_DWithin(s.location, me.p, LEAST(s.delivery_radius_m, $4))      -- radius layanan toko
ORDER BY distance_m, s.id
LIMIT 21;                                                               -- keyset: (distance_m, id) > cursor
```
Status buka efektif dihitung di Rust: `is_open_manual AND (closed_until IS NULL OR closed_until<now()) AND dalam store_hours`.

## 5.4 Seed Data Wajib

`system_settings` (semua key §4.0), `categories` awal (Sayur & Buah, Makanan & Minuman, Sembako, Kebutuhan Rumah, Daging & Ikan, Jajanan, Lainnya), `wa_templates` (§SYS-02), 1 akun `SUPER_ADMIN` dibuat lewat CLI `cargo run -- admin:create` (bukan lewat seed berpassword).

---

# 6. Spesifikasi REST API Contract (Rust Backend)

## 6.1 Konvensi Umum

- **Base URL:** `https://api.daridanke.id/api/v1`. Hanya HTTPS (HSTS). Content-Type `application/json; charset=utf-8` (kecuali webhook).
- **Header wajib (klien):**

| Header | Nilai | Keterangan |
|---|---|---|
| `Authorization` | `Bearer <access_jwt>` | Semua endpoint kecuali `/auth/*` publik, `/public/*`, `/webhooks/*` |
| `X-App-Id` | `com.daridanke.buyer` / `com.daridanke.seller` / `web-seller` / `web-admin` | Harus cocok klaim `app_pkg` |
| `X-App-Version` | semver | Di bawah `min_app_version` → `426 APP_UPGRADE_REQUIRED` |
| `X-Device-Id` | UUID instalasi | Terikat ke `devices` |
| `X-Integrity-Token` | token Play Integrity | Wajib pada: login, `POST /buyer/orders`, `/seller/orders/{id}/dispatch`, `/deliver` (Android) |
| `Idempotency-Key` | UUID v4 | Wajib: `POST /buyer/orders`, `POST /buyer/orders/{id}/disputes`; disarankan semua POST mutasi |
| `X-Request-Id` | UUID | Opsional; dikembalikan di respons untuk korelasi log |
| `Accept-Language` | `id-ID` | |

- **Web Admin / Web Seller:** otentikasi via cookie `HttpOnly` + header `X-CSRF-Token` (double-submit); API yang sama dapat menerima Bearer untuk web seller bila dikonfigurasi.
- **Envelope sukses:** `{ "data": <T>, "meta": { "request_id": "…", "next_cursor": "…" | null } }`
- **Envelope error:** `{ "error": { "code": "STRING", "message": "id-ID", "details": [ { "field": "qty", "issue": "MIN_1" } ] }, "meta": { "request_id": "…" } }`
- **Paginasi:** `?limit=20&cursor=<opaque>` (keyset). Maks `limit` 50.
- **Versi:** path `/v1`; perubahan breaking → `/v2`.

### Kode Error Standar

| HTTP | `error.code` | Arti |
|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid (`details[]`) |
| 401 | `UNAUTHENTICATED` / `TOKEN_EXPIRED` / `TOKEN_REUSE_DETECTED` | |
| 403 | `FORBIDDEN_ROLE` / `ROLE_MISMATCH` / `AUDIENCE_MISMATCH` / `ACCOUNT_SUSPENDED` / `ACCOUNT_BLACKLISTED` / `MOCK_LOCATION_DETECTED` / `INTEGRITY_FAILED` / `COD_BLOCKED` | |
| 404 | `NOT_FOUND` | Juga dipakai untuk objek milik orang lain (cegah enumerasi) |
| 409 | `INVALID_STATE_TRANSITION` / `INSUFFICIENT_STOCK` / `PRICE_CHANGED` / `STORE_CLOSED` / `VERSION_CONFLICT` / `ALREADY_EXISTS` | |
| 410 | `QUOTE_EXPIRED` / `PIN_EXPIRED` | |
| 422 | `OUT_OF_RADIUS` / `BELOW_MIN_ORDER` / `COD_LIMIT_EXCEEDED` / `IDEMPOTENCY_KEY_REUSED` / `OTP_INVALID` / `PIN_INVALID` / `COMPLAINT_WINDOW_CLOSED` | |
| 423 | `PIN_LOCKED` / `OTP_LOCKED` / `ACCOUNT_LOCKED` | |
| 426 | `APP_UPGRADE_REQUIRED` | |
| 429 | `RATE_LIMITED` / `ORDER_LIMIT` | Header `Retry-After` |
| 503 | `MAINTENANCE` | |

## 6.2 Tipe Bersama (Rust `serde` ↔ TypeScript ↔ Dart)

```rust
// Rust (crate `shared`/`dto`)
#[derive(Serialize, Deserialize, Clone, Copy)] pub struct GeoPoint { pub lat: f64, pub lng: f64 }
#[derive(Serialize, Deserialize)] pub struct GpsFix { pub lat: f64, pub lng: f64, pub accuracy_m: f32,
  pub captured_at: DateTime<Utc>, pub is_mock: bool, pub provider: String }
#[derive(Serialize, Deserialize, sqlx::Type)] #[sqlx(type_name="order_status", rename_all="SCREAMING_SNAKE_CASE")]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum OrderStatus { PendingSeller, Accepted, Preparing, OutForDelivery, DeliveredPaid, Completed, RejectedBySeller,
  CancelledByBuyer, CancelledBySeller, AutoCancelled, DeliveryFailed, Disputed, Refunded }
#[derive(Serialize)] pub struct Envelope<T> { pub data: T, pub meta: Meta }
#[derive(Serialize)] pub struct Meta { pub request_id: Uuid, pub next_cursor: Option<String> }
```
```ts
// TypeScript (web/src/lib/api/types.ts)
export interface GeoPoint { lat: number; lng: number }
export interface GpsFix extends GeoPoint { accuracy_m: number; captured_at: string; is_mock: boolean; provider: string }
export type OrderStatus = 'PENDING_SELLER'|'ACCEPTED'|'PREPARING'|'OUT_FOR_DELIVERY'|'DELIVERED_PAID'|'COMPLETED'
  |'REJECTED_BY_SELLER'|'CANCELLED_BY_BUYER'|'CANCELLED_BY_SELLER'|'AUTO_CANCELLED'|'DELIVERY_FAILED'|'DISPUTED'|'REFUNDED';
export type Unit = 'pcs'|'kg'|'gram'|'ikat'|'porsi'|'bungkus'|'liter'|'pack'|'lusin';
export interface Envelope<T> { data: T; meta: { request_id: string; next_cursor: string | null } }
export interface ApiError { error: { code: string; message: string; details?: { field: string; issue: string }[] }; meta: { request_id: string } }
export interface AuthTokens { access_token: string; access_expires_in: number; refresh_token: string; user: UserSummary }
export interface UserSummary { id: string; role: 'BUYER'|'SELLER'|'ADMIN'; full_name: string; phone_e164?: string }
```
Dart: model dengan `json_serializable`, `@JsonKey(name: 'snake_case')`, enum `@JsonEnum(fieldRename: FieldRename.screamingSnake)`, `DateTime` UTC.

## 6.3 Autentikasi (3 grup terpisah)

| Method | Path | Auth | Deskripsi |
|---|---|---|---|
| POST | `/auth/buyer/otp/request` | — | `{phone, purpose}` → kirim OTP WA |
| POST | `/auth/buyer/register` | — | `{full_name, phone, password, otp_code, tos_version, device:{…}}` |
| POST | `/auth/buyer/login` | — | `{phone, password, device}` (+ `otp_code` jika perangkat baru) |
| POST | `/auth/buyer/refresh` | refresh token | rotasi token |
| POST | `/auth/buyer/logout` | Bearer | cabut family |
| POST | `/auth/buyer/password/reset` | — | `{phone, otp_code, new_password}` |
| POST | `/auth/seller/otp/request` · `/register` · `/login` · `/refresh` · `/logout` · `/password/reset` | — | Sama dengan buyer; `aud` = `daridanke-seller` (APK) atau `daridanke-seller-web` (web; dibedakan `X-App-Id`) |
| POST | `/auth/admin/login` | — | `{email,password}` → `{mfa_required:true, mfa_token}` |
| POST | `/auth/admin/mfa/verify` | mfa_token | `{totp_code}` → sesi cookie |
| POST | `/auth/admin/logout` | cookie | |
| GET | `/me` | Bearer | profil sesuai role |
| GET/DELETE | `/me/sessions` · `/me/sessions/{id}` | Bearer | lihat/cabut sesi |
| DELETE | `/me` | Bearer | hapus akun (anonimisasi) |

**Contoh — `POST /auth/buyer/login`**
```json
// Request
{ "phone": "+628123456789", "password": "••••••••",
  "device": { "device_id": "6f1c…", "platform": "android", "app_version": "1.0.0", "fcm_token": "…" } }
// 200
{ "data": { "access_token": "eyJ…", "access_expires_in": 900, "refresh_token": "r_8Qx…",
  "user": { "id": "0193…", "role": "BUYER", "full_name": "Budi", "phone_e164": "+628123456789" } },
  "meta": { "request_id": "…", "next_cursor": null } }
// 403 saat akun SELLER mencoba login di endpoint buyer
{ "error": { "code": "ROLE_MISMATCH", "message": "Akun ini bukan akun pembeli." }, "meta": { "request_id": "…" } }
```
JWT claims: `{ "iss":"daridanke","sub":"<user_id>","aud":"daridanke-buyer","role":"BUYER","app_pkg":"com.daridanke.buyer","did":"<device_uuid>","jti":"…","iat":…,"exp":… }` — algoritma **EdDSA (Ed25519)** atau RS256; kunci dirotasi (`kid`).

## 6.4 Public

| Method | Path | Deskripsi |
|---|---|---|
| GET | `/public/config` | Opsi radius, versi minimum, mode pemeliharaan, URL ToS |
| GET | `/public/stats` | Jumlah toko/order (cache 10 mnt) untuk landing |
| GET | `/public/categories` | Pohon kategori aktif |
| GET | `/o/{short_code}` (web) | Deep link order: redirect ke login lalu detail order |

## 6.5 Pembeli — `/buyer/*` (extractor `AuthBuyer`, `aud=daridanke-buyer`)

| Method | Path | Request | Response `data` |
|---|---|---|---|
| POST | `/buyer/location/check` | `GpsFix` (+integrity) | `{ ok, reason? }` |
| GET | `/buyer/discover/stores` | `lat,lng,accuracy_m,is_mock,radius_m,q,category_id[],min_rating,open_only,sort(distance\|rating),cursor,limit` | `StoreCard[]` |
| GET | `/buyer/discover/products` | + `min_price,max_price,sort(distance\|price_asc\|price_desc\|newest)` | `ProductCard[]` |
| GET | `/buyer/stores/{id}` | `lat,lng` | `StoreDetail` (404 bila di luar radius efektif) |
| GET | `/buyer/stores/{id}/products` | `category_id,q,cursor` | `ProductCard[]` |
| GET | `/buyer/products/{id}` | `lat,lng` | `ProductDetail` |
| GET | `/buyer/stores/{id}/reviews` | `cursor` | `Review[]` |
| GET | `/buyer/cart` | — | `Cart` |
| PUT | `/buyer/cart/items/{product_id}` | `{qty, note?}` (qty 0 = hapus) | `Cart` |
| DELETE | `/buyer/cart` | — | `204` |
| GET/POST | `/buyer/addresses` · PUT/DELETE `/buyer/addresses/{id}` | `AddressInput` | `Address` |
| POST | `/buyer/checkout/quote` | `{address_id \| address_input, gps: GpsFix}` | `Quote` |
| POST | `/buyer/orders` | `{quote_id, buyer_note?, gps: GpsFix}` + `Idempotency-Key` + integrity | `OrderDetail` (201) |
| GET | `/buyer/orders` | `status[],cursor,updated_since` | `OrderSummary[]` |
| GET | `/buyer/orders/{id}` | — | `OrderDetail` |
| POST | `/buyer/orders/{id}/cancel` | `{reason_code, reason_text?}` | `OrderDetail` |
| GET | `/buyer/orders/{id}/handover` | — | `{ pin, qr_payload, expires_at, warning }` (hanya status `OUT_FOR_DELIVERY`) |
| POST | `/buyer/orders/{id}/confirm-received` | — | `OrderDetail` |
| GET/POST | `/buyer/orders/{id}/messages` | `{body}` | `Message[]` |
| POST | `/buyer/orders/{id}/disputes` | `DisputeInput` + `Idempotency-Key` | `Dispute` (201) |
| GET | `/buyer/disputes` · `/buyer/disputes/{id}` | — | `Dispute` |
| POST | `/buyer/disputes/{id}/messages` | `{body, media_ids[]}` | `Message` |
| POST | `/buyer/disputes/{id}/refund/confirm` | `{received: boolean, note?}` | `Dispute` |
| POST | `/buyer/orders/{id}/review` | `{rating, comment?}` | `Review` |
| POST | `/buyer/media/presign` | `{purpose, mime_type, size_bytes, sha256}` | `{media_id, upload_url, headers, expires_in}` |
| POST | `/buyer/media/{id}/complete` | — | server validasi magic-bytes → `verified` |
| PUT | `/buyer/devices/fcm` | `{fcm_token}` | `204` |

**`GET /buyer/discover/stores` — respons**
```json
{ "data": [ { "id":"0193…","name":"Warung Bu Sri","cover_url":"https://…","distance_m":820,"is_open":true,
    "delivery_radius_m":3000,"rating_avg":4.7,"rating_count":132,"min_order_amount":15000,
    "estimated_fee":3000,"est_prep_minutes":15,"category_names":["Sayur & Buah"] } ],
  "meta": { "request_id":"…","next_cursor":"eyJkIjo4MjAsImlkIjoiMDE5My4uLiJ9" } }
```
**`POST /buyer/checkout/quote`**
```json
// Request
{ "address_id":"0193…", "gps": { "lat":-6.2001,"lng":106.8166,"accuracy_m":8.5,"captured_at":"2026-12-02T10:00:00Z","is_mock":false,"provider":"fused" } }
// 200
{ "data": { "quote_id":"q_01H…","expires_at":"2026-12-02T10:05:00Z","store_id":"0193…",
  "items":[{"product_id":"…","name":"Tomat","unit":"kg","unit_price":18000,"qty":1.5,"line_total":27000}],
  "subtotal_amount":27000,"delivery_fee":3000,"total_amount":30000,"distance_m":1240,
  "eligibility":{"eligible":true,"reasons":[]},"cod_limit":150000,"est_minutes":25 }, "meta":{…} }
```
**`POST /buyer/orders`** → `201`
```json
{ "data": { "id":"0193…","order_code":"DDK-20261202-7F3A","status":"PENDING_SELLER","expires_at":"2026-12-02T10:10:00Z",
  "total_amount":30000,"payment_method":"COD","store":{"id":"…","name":"Warung Bu Sri"},"items":[…],
  "timeline":[{"status":"PENDING_SELLER","at":"2026-12-02T10:00:03Z"}],"version":1 }, "meta":{…} }
```
Validasi server (urut): auth+audience → integrity → idempotency → akun/COD aktif → rate limit → quote valid → T1 guard → transaksi.

**`DisputeInput`**
```json
{ "reason":"DAMAGED","description":"Telur pecah 4 butir dari 10","items":[{"order_item_id":"…","qty":4}],
  "requested_amount":12000,"media_ids":["…","…"] }
```

## 6.6 Penjual — `/seller/*` (extractor `AuthSeller`, `aud ∈ {daridanke-seller, daridanke-seller-web}`)

| Method | Path | Request | Response |
|---|---|---|---|
| GET/PUT | `/seller/store` | `StoreUpdate` (nama, deskripsi, foto, kontak) | `Store` |
| POST | `/seller/store/onboarding` | data wizard + `media_ids` KYC + `location` (+GPS) | `Store` (`PENDING_REVIEW`) |
| PUT | `/seller/store/location` | `{location, gps}` | `Store` (`pending_location`, perlu approval) |
| PUT | `/seller/store/radius` | `{delivery_radius_m}` (400 jika di luar batas global) | `Store` |
| PUT | `/seller/store/open` | `{is_open, closed_until?}` | `Store` |
| PUT | `/seller/store/hours` | `[{weekday,open_time,close_time}]` | `[…]` |
| PUT | `/seller/store/delivery-fee` | `{fee_mode, fee_flat?, fee_tiers?, min_order_amount, est_prep_minutes}` | `Store` |
| POST | `/seller/heartbeat` | `{gps?}` | `204` (tiap 60 dtk saat app aktif) |
| GET/POST | `/seller/products` | `ProductInput` | `Product` |
| GET/PUT/DELETE | `/seller/products/{id}` | | |
| PATCH | `/seller/products/{id}/stock` | `{stock}` atau `{delta}` | `Product` |
| PATCH | `/seller/products/{id}/status` | `{status}` | `Product` |
| GET | `/seller/orders` | `status[],date_from,date_to,cursor,updated_since` | `SellerOrderSummary[]` |
| GET | `/seller/orders/{id}` | — | `SellerOrderDetail` (nomor pembeli hanya jika `seller_phone_revealed`) |
| POST | `/seller/orders/{id}/accept` | `{version}` | `SellerOrderDetail` |
| POST | `/seller/orders/{id}/reject` | `{reason_code, reason_text?}` | |
| POST | `/seller/orders/{id}/preparing` | — | |
| POST | `/seller/orders/{id}/dispatch` | `{gps: GpsFix}` + integrity | |
| POST | `/seller/orders/{id}/deliver` | `{pin, gps: GpsFix, photo_media_id?, override_reason?}` + integrity | `SellerOrderDetail` |
| POST | `/seller/orders/{id}/delivery-failed` | `{gps, note, photo_media_id, contact_attempts}` | |
| POST | `/seller/orders/{id}/cancel` | `{reason_code, reason_text}` | |
| POST | `/seller/orders/{id}/handover/reissue` | `{reason}` | `204` (PIN baru ke pembeli) |
| GET/POST | `/seller/orders/{id}/messages` | | |
| GET | `/seller/disputes` · `/seller/disputes/{id}` | | `Dispute` |
| POST | `/seller/disputes/{id}/respond` | `{action:'ACCEPT'\|'CONTEST', message, media_ids[]}` | |
| POST | `/seller/refunds/{id}/mark-paid` | `{proof_media_id?, note}` | `RefundLedger` |
| GET | `/seller/dashboard` | `period` | `{orders_today, cash_today, accept_rate, rating, active_strikes}` |
| GET | `/seller/strikes` | | `Strike[]` |
| POST | `/seller/media/presign` · `/seller/media/{id}/complete` | | |
| PUT | `/seller/devices/fcm` · `/seller/web-push/subscribe` | | |

**`POST /seller/orders/{id}/deliver`**
```json
// Request
{ "pin":"482915","gps":{"lat":-6.2011,"lng":106.8172,"accuracy_m":6,"captured_at":"2026-12-02T10:41:00Z","is_mock":false,"provider":"fused"},"photo_media_id":null }
// 200 → status DELIVERED_PAID
// 422 { "error": { "code":"PIN_INVALID","message":"PIN salah. Sisa percobaan: 3","details":[{"field":"attempts_left","issue":"3"}] } }
// 423 { "error": { "code":"PIN_LOCKED","message":"Terlalu banyak percobaan. Coba lagi 30 menit." } }
// 422 { "error": { "code":"OUT_OF_RANGE","message":"Anda terlalu jauh dari titik antar (310 m)." } }
```

## 6.7 Admin — `/admin/*` (extractor `AuthAdmin(permission)`, cookie + CSRF + TOTP)

| Method | Path | Izin | Deskripsi |
|---|---|---|---|
| GET | `/admin/dashboard/summary` | semua | KPI |
| GET | `/admin/stores` · `/admin/stores/{id}` | OPS+ | filter status/cari |
| POST | `/admin/stores/{id}/approve` · `/reject` · `/suspend` · `/activate` | OPS+ | `{reason, until?}` |
| POST | `/admin/stores/{id}/location/approve` · `/reject` | OPS+ | |
| GET | `/admin/stores/{id}/documents/{doc_id}/url` | OPS+ | signed URL 60 dtk, dicatat audit |
| GET | `/admin/buyers` · `/admin/buyers/{id}` | semua baca | |
| POST | `/admin/users/{id}/suspend` · `/activate` · `/blacklist` | OPS+, MEDIATOR | `{reason, until?}` |
| POST | `/admin/users/{id}/strikes/reset` | SUPER | |
| GET | `/admin/orders` · `/admin/orders/{id}` | semua baca | filter; `/stream` SSE |
| POST | `/admin/orders/{id}/force-cancel` | OPS+ | `{reason}` |
| GET | `/admin/disputes` · `/admin/disputes/{id}` | MEDIATOR+ | antrean + bukti + log |
| POST | `/admin/disputes/{id}/decision` | MEDIATOR+ | `{decision, amount?, return_required?, note}` |
| POST | `/admin/disputes/{id}/request-evidence` | MEDIATOR+ | `{to:'BUYER'\|'SELLER', message}` |
| POST | `/admin/refunds/{id}/mark-defaulted` · `/force` | MEDIATOR+ | |
| GET | `/admin/notifications` | semua baca | log outbox WA/FCM |
| POST | `/admin/notifications/{id}/retry` | OPS+ | |
| GET/PUT | `/admin/settings` · `/admin/settings/{key}` | SUPER (kategori/template: OPS) | validasi rentang; `GET /admin/settings/{key}/history`, `POST …/rollback` |
| GET/POST/PUT | `/admin/wa-templates` | OPS+ | |
| GET/POST/PUT/DELETE | `/admin/categories` | OPS+ | |
| GET/POST/PUT | `/admin/admins` | SUPER | |
| GET | `/admin/audit-logs` | SUPER | |
| GET | `/admin/reports/orders.csv` · `/stores.csv` | OPS+ | |

## 6.8 Webhook WhatsApp (Meta Cloud API)

| Method | Path | Detail |
|---|---|---|
| GET | `/webhooks/whatsapp` | Verifikasi: cocokkan `hub.verify_token` dengan secret; balas `hub.challenge` |
| POST | `/webhooks/whatsapp` | Wajib header `X-Hub-Signature-256: sha256=<hmac>` (HMAC-SHA256 *raw body* dengan `WA_APP_SECRET`, perbandingan *constant-time*); tolak 401 jika salah. Proses idempoten berdasarkan `message.id`+`status`. Balas 200 cepat (<2 dtk), proses lanjut asinkron |

Payload status yang ditangani: `entry[].changes[].value.statuses[]` → `{id, status: sent|delivered|read|failed, errors[]}` → update `notification_outbox.provider_message_id`. Pesan masuk (`messages[]`): dibalas template bantuan "Buka aplikasi untuk menindaklanjuti" + `STOP` menandai opt-out; tidak ada aksi bisnis dari isi pesan.

## 6.9 Operasional

| Path | Keterangan |
|---|---|
| `GET /healthz` | liveness |
| `GET /readyz` | cek DB + migrasi |
| `GET /metrics` | Prometheus (jaringan internal/Basic Auth) |
| `GET /openapi.json` | dihasilkan `utoipa`; sumber untuk generator klien TS/Dart (`openapi-typescript`, `openapi-generator`) |

## 6.10 Rate Limit Matrix

| Endpoint | Batas | Kunci |
|---|---|---|
| OTP request | 5/jam & 1/60 dtk per nomor; 10/jam per IP; 20/hari per perangkat | phone, ip, device |
| OTP verify | 5 percobaan per OTP | otp id |
| Login | 5 gagal/15 mnt (lockout 15 mnt, ×2 progresif maks 24 jam) | akun + IP |
| `POST /buyer/orders` | 3/mnt, 10/hari/akun; maks `max_active_orders_per_buyer` aktif | buyer |
| Handover PIN | 5 salah → kunci 30 mnt | order |
| Search/Discovery | 60/mnt | buyer |
| Upload presign | 30/jam | user |
| Admin login | 5/15 mnt per IP + akun | |
| Webhook | validasi signature; 600/mnt | IP Meta |
| Global default | 120/mnt per user, 300/mnt per IP | |

---

# 7. Security, Anti-Fraud & Non-Functional Requirements

## 7.1 Autentikasi & Sesi
| ID | Persyaratan |
|---|---|
| SEC-01 | Password: argon2id (m=64MB, t=3, p=1), pepper dari env, min 8 karakter, cek daftar password umum. |
| SEC-02 | Access JWT 15 mnt (EdDSA, `kid` rotasi 90 hari); refresh opaque, hash di DB, rotasi + reuse detection, terikat device. Flutter menyimpan token di `flutter_secure_storage` (Keystore). Web seller: cookie HttpOnly; admin: cookie + CSRF + TOTP. |
| SEC-03 | Admin 2FA TOTP wajib, kode pemulihan sekali-pakai, IP allowlist opsional, sesi 8 jam, re-auth untuk aksi sensitif (keputusan sengketa, ubah setting). |
| SEC-04 | OTP: 6 digit CSPRNG, simpan HMAC, TTL 300 dtk, 5 percobaan, cooldown, rate limit per nomor/IP/perangkat; respons seragam (tidak membocorkan keberadaan akun). |
| SEC-05 | Login perangkat baru → OTP; notifikasi login baru; pencabutan sesi jarak jauh. |

## 7.2 Keamanan GPS Android (APK Pembeli, juga dipakai APK Penjual saat dispatch/serah-terima)
| ID | Persyaratan |
|---|---|
| SEC-10 | Klien: `Location.isMock`/`isFromMockProvider`; larang lanjut bila `true` (policy `BLOCK`). |
| SEC-11 | Klien: deteksi opsi pengembang "Select mock location app" aktif & aplikasi lokasi palsu terpasang (informasi pendukung, bukan penentu tunggal), root/emulator/hook (`frida`, `xposed`) indikatif. |
| SEC-12 | **Play Integrity API (standard request)**: nonce = `sha256(user_id‖request_hash‖timestamp)`; backend memanggil `decodeIntegrityToken`, memeriksa `requestDetails.requestPackageName` cocok `X-App-Id`, `appIntegrity.appRecognitionVerdict=PLAY_RECOGNIZED`, `certificateSha256Digest` ∈ daftar sertifikat resmi, `deviceIntegrity.deviceRecognitionVerdict ∋ MEETS_DEVICE_INTEGRITY`, usia token ≤ 2 mnt, nonce belum pernah dipakai (anti-replay, `SET integ:nonce:{hash} 1 NX EX 180` di Redis). Gagal → `403 INTEGRITY_FAILED`. |
| SEC-13 | Server: validasi sebaran akurasi (`accuracy_m` 1–100 wajar), kecepatan antar-fix (> 200 km/jam → `IMPOSSIBLE_SPEED`), `captured_at` segar (≤2 mnt), konsistensi dengan IP geolokasi kasar (hanya sinyal skor, bukan blokir), jarak titik GPS ke alamat antar. Skor risiko → `ALLOW`/`CHALLENGE`(minta foto/ulang)/`BLOCK`; log ke `gps_integrity_events`. |
| SEC-14 | Penegakan ulang pada checkout & serah-terima (bukan hanya saat browsing); penjual pun wajib GPS asli saat `dispatch`/`deliver`/`delivery-failed`. |
| SEC-15 | Jujur soal batas: deteksi sisi-klien dapat dibypass di perangkat root; karena itu keputusan akhir berbasis **attestation server-side + heuristik + sanksi**, dan nilai COD dibatasi per tier sebagai mitigasi residu risiko. |

## 7.3 Anti-Fraud COD & Reputasi
| ID | Persyaratan |
|---|---|
| SEC-20 | Verifikasi nomor WA via OTP wajib sebelum order pertama; satu perangkat maks 3 akun buyer aktif. |
| SEC-21 | Rate limit & batas order aktif/harian (§6.10, §4.0); batas nilai COD per tier (`NEW` ≤ Rp150.000 → naik bertahap). |
| SEC-22 | Strike: pembatalan sepihak terlambat, no-show antar, komplain palsu, mock GPS. 3 strike/30 hari → COD diblokir 7 hari; 5 → suspend; pengulangan/penipuan terbukti → blacklist (hash nomor + perangkat + KTP-hash penjual). Penjual: cancel/auto-cancel/refund default, rasio terlalu tinggi → turun peringkat → suspend. Strike kedaluwarsa 90 hari. Selalu ada jalur banding ke admin. |
| SEC-23 | PIN serah-terima (§3.5): CSPRNG, argon2id, lockout, kedaluwarsa, tidak pernah lewat WA/penjual, `FLAG_SECURE`. |
| SEC-24 | Deteksi pola: banyak order batal dari satu perangkat/alamat/jaringan, order ke toko yang sama berulang dibatalkan, banyak akun satu perangkat, jarak order mencurigakan → tandai untuk admin & naikkan friksi (limit turun). |
| SEC-25 | Perlindungan penjual: order dengan integritas gagal tidak diteruskan; nomor pembeli baru terbuka setelah ACCEPTED; bukti serah-terima (PIN+GPS+waktu) tersimpan permanen untuk mediasi; pembeli baru dengan nilai besar dapat ditolak sistem otomatis. |
| SEC-26 | Perlindungan pembeli: PIN adalah persetujuan; pembeli dapat menolak sebelum membagikan PIN; jendela komplain dengan bukti; mediasi netral; ledger refund + sanksi bila penjual wanprestasi; ulasan terverifikasi; laporan toko/penjual (`report` v1.1). |
| SEC-27 | Keselamatan fisik: pesan keselamatan di app, tidak menampilkan alamat rumah pembeli ke penjual sebelum ACCEPTED, alamat dihapus dari tampilan penjual setelah order final + 7 hari (akses admin tetap). |
| SEC-28 | Barang terlarang: daftar kategori/kata kunci terlarang, moderasi, pelaporan. |

## 7.4 Proteksi API & Aplikasi (Rust)
| ID | Persyaratan |
|---|---|
| SEC-30 | Validasi input ketat: `serde` + `validator` (panjang, regex, rentang); tolak field tak dikenal (`#[serde(deny_unknown_fields)]`); sanitasi teks bebas (strip kontrol, batasi panjang); escape output di web (Svelte default). |
| SEC-31 | SQL hanya lewat `sqlx` query terparametrisasi/`query!` (compile-time check); tanpa string concat. |
| SEC-32 | Otorisasi di repository (filter `owner`), tes IDOR otomatis tiap endpoint objek. Objek orang lain → `404`. |
| SEC-33 | Header keamanan: HSTS, `X-Content-Type-Options`, CSP ketat di web (tanpa inline script, nonce), `Referrer-Policy`, `Permissions-Policy` (geolocation hanya origin sendiri). CORS allowlist origin web saja. |
| SEC-34 | Batas ukuran body (1 MB JSON), timeout request 15 dtk, batas koneksi, `tower` concurrency limit. |
| SEC-35 | Idempotensi: tabel `idempotency_keys` (request hash). Transisi order memakai `version` + `FOR UPDATE`; worker idempoten (`dedupe_key`). Lapisan cepat idempotensi di Redis (`SET idem:{user}:{key} NX EX 86400`) tetap diverifikasi ulang oleh tabel Postgres sebagai sumber kebenaran. |
| SEC-36 | Upload: presigned PUT dengan batas ukuran/tipe; backend memverifikasi magic-bytes & ukuran pada `complete`; nama objek acak; EXIF dibersihkan (strip GPS kecuali bukti serah-terima yang disimpan terpisah); bucket privat untuk KYC/bukti; signed URL ≤60 dtk; antivirus (ClamAV) opsional. |
| SEC-37 | Rahasia di env/secret manager (tidak di repo); enkripsi kolom sensitif (NIK, PIN, TOTP secret) AES-256-GCM dengan KEK dari KMS/env; rotasi kunci. |
| SEC-38 | Webhook: verifikasi HMAC, replay window, idempotensi; allowlist IP Meta opsional. |
| SEC-39 | Dependency: `cargo audit`/`cargo deny`, `npm audit`, `flutter pub outdated` di CI; SAST; scan secret. |
| SEC-40 | Flutter: obfuscation (`--obfuscate --split-debug-info`), pinning sertifikat (SPKI), larang `usesCleartextTraffic`, `android:allowBackup=false`, `FLAG_SECURE` pada layar PIN/KYC, jangan log data sensitif, ProGuard/R8. |
| SEC-41 | Pencatatan audit: semua aksi admin & transisi order; log tidak memuat PIN/token/password/NIK. |

## 7.5 Non-Functional Requirements
| Kategori | Target |
|---|---|
| Performa | p95 discovery ≤ 300 ms (5.000 toko, indeks GiST); p95 endpoint lain ≤ 200 ms; checkout ≤ 500 ms; cold start app < 3 dtk |
| Ketersediaan | 99,5% bulanan v1; zero-downtime deploy (rolling); migrasi backward-compatible |
| Skalabilitas | API stateless horizontal; worker dengan `SKIP LOCKED` dapat >1 instance; connection pool `sqlx` (maks 20/instance) |
| Keandalan | Outbox + retry; job idempoten; backup PITR (WAL) + snapshot harian, RPO ≤ 15 mnt, RTO ≤ 2 jam; uji restore bulanan |
| Observability | `tracing` JSON + `request_id`; metrik Prometheus (order per status, latensi, error, antrean outbox, job lag, rasio gagal WA); alert: job lag >60 dtk, WA gagal >10%, 5xx >1%, sengketa lewat SLA |
| Kompatibilitas | Android 8.0+ (API 26+), Flutter stable; web: 2 versi mayor terakhir Chrome/Safari/Firefox; mobile viewport ≥320 px |
| Aksesibilitas | Target kontras WCAG AA, label semantik, ukuran sentuh ≥48 dp |
| Lokalisasi | id-ID; format Rupiah `Rp 12.500`; tanggal `02 Des 2026, 17.00 WIB` |
| Offline | Buyer: tampilkan cache terakhir + banner; aksi mutasi butuh online. Seller web: PWA shell cache |
| Pengujian | Unit (Rust/Dart/TS), integrasi API dengan Postgres nyata (`sqlx::test`), E2E (Playwright untuk web; `integration_test` Flutter), uji state-machine properti, uji IDOR/RBAC, uji beban k6 (checkout, discovery), uji race (accept ganda, PIN brute force) |
| CI/CD | Lint+test+audit; build APK/AAB bertanda tangan (keystore terpisah buyer/seller); container Rust; migrasi otomatis terkontrol |

## 7.6 Privasi & Kepatuhan (UU PDP No. 27/2022)
- Persetujuan eksplisit & versi ToS/Privasi; kebijakan privasi memuat tujuan penggunaan lokasi.
- Minimisasi: lokasi pembeli hanya disimpan pada pesanan & alamat tersimpan; pelacakan GPS kontinu tidak dilakukan.
- Hak subjek data: ekspor data, hapus akun (anonimisasi nama/telepon/alamat; data transaksi dipertahankan terpisah untuk kewajiban hukum), retensi: bukti sengketa 24 bulan, KYC 24 bulan sejak penutupan toko, log audit 5 tahun.
- Notifikasi insiden data ≤ 3×24 jam sesuai regulasi; DPO kontak di app.

## 7.7 Operasional Produksi
- Environment: `dev`, `staging`, `prod`; konfigurasi 12-factor (`.env.example` lengkap, tidak ada default rahasia).
- Prasyarat go-live: akun WhatsApp Business terverifikasi + template disetujui Meta; Play Console 2 aplikasi; Firebase project; kunci Play Integrity; bucket object storage; Redis 7 (managed/HA, `maxmemory-policy allkeys-lru` untuk cache, persistence AOF `everysec`); domain & TLS; kebijakan ToS/Privasi; SUPER_ADMIN pertama; seed kategori & pengaturan.
- Runbook: WA down (fallback FCM + perpanjangan timer), DB failover, rollback pengaturan, pencabutan massal sesi.

## 7.8 Hal di Luar Cakupan v1 (keputusan eksplisit agar tidak ambigu)
- Pembayaran non-tunai/escrow/dompet: **tidak ada**; hook `platform_fee_percent` + `refund_ledger` disiapkan agar komisi dapat ditagih via saldo setoran penjual pada v2.
- Kurir pihak ketiga, multi-toko per akun, multi-cabang, kupon/promo, live-chat suara, iOS.
- Ulasan balasan penjual, banding bertingkat, laporan toko (v1.1).

## 7.9 Definition of Done (ringkas, untuk AI generator)
1. Semua endpoint §6 diimplementasikan dengan skema OpenAPI valid; 2. migrasi DDL §5 berjalan bersih di Postgres 16 + PostGIS 3; 3. tabel transisi §3.3 memiliki tes untuk setiap sel valid & tiap kombinasi tidak valid; 4. tes IDOR/RBAC lulus untuk seluruh pasangan role×endpoint (§2.2); 5. checkout idempoten & atomik (tes konkurensi); 6. worker auto-cancel teruji dengan jam yang dapat dimajukan (`Clock` trait); 7. klien Flutter/Svelte menangani seluruh kode error §6.1; 8. dua APK terbangun dengan `applicationId` & keystore berbeda dan tidak dapat memakai token silang.

---

# 8. Blueprint Struktur Folder Proyek

Monorepo disarankan (`daridanke/`) atau 4 repo terpisah; struktur tiap deliverable sama.

```
daridanke/
├─ backend/            # Rust
├─ mobile-buyer/       # Flutter APK 1 (com.daridanke.buyer)
├─ mobile-seller/      # Flutter APK 2 (com.daridanke.seller)
├─ web/                # SvelteKit + TypeScript (/seller PWA, /admin)
├─ openapi/openapi.json      # artefak dihasilkan backend, sumber klien
├─ infra/              # docker-compose (postgres+postgis, redis, minio), nginx, CI
└─ docs/FRD.md
```

## 8.1 Backend Rust — `backend/`
```
backend/
├─ Cargo.toml                      # workspace
├─ .env.example
├─ Dockerfile
├─ migrations/                     # sqlx migrate (0001_extensions, 0002_enums, … sesuai §5.2, 9000_seed)
├─ crates/
│  ├─ api/                         # binary: server HTTP + worker (flag --mode api|worker|all)
│  │  └─ src/
│  │     ├─ main.rs                # bootstrap, tracing, config, graceful shutdown
│  │     ├─ app.rs                 # Router, layers (trace, cors, limits, security headers)
│  │     ├─ state.rs               # AppState { db, redis, settings_cache, s3, wa, fcm, integrity, clock }
│  │     ├─ config.rs              # envy/figment
│  │     ├─ error.rs               # AppError -> envelope + kode §6.1 (IntoResponse)
│  │     ├─ extractors/            # auth_buyer.rs, auth_seller.rs, auth_admin.rs, idempotency.rs, client_headers.rs, gps.rs
│  │     ├─ middleware/            # request_id.rs, rate_limit.rs, csrf.rs, app_version.rs, maintenance.rs
│  │     └─ routes/
│  │        ├─ mod.rs
│  │        ├─ auth_buyer.rs  auth_seller.rs  auth_admin.rs  me.rs  public.rs
│  │        ├─ buyer/   { discover.rs cart.rs addresses.rs checkout.rs orders.rs handover.rs disputes.rs reviews.rs media.rs }
│  │        ├─ seller/  { store.rs products.rs orders.rs disputes.rs dashboard.rs media.rs }
│  │        ├─ admin/   { dashboard.rs stores.rs users.rs orders.rs disputes.rs notifications.rs settings.rs categories.rs admins.rs audit.rs reports.rs }
│  │        └─ webhooks/whatsapp.rs
│  ├─ domain/                      # logika murni (tanpa I/O): 
│  │  └─ src/ { order_state.rs (OrderStateMachine + tabel T1–T20), pricing.rs, geo.rs, fee.rs, strikes.rs, trust.rs, pin.rs, validation.rs, clock.rs }
│  ├─ cache/                       # redis.rs (pool, key builder, Lua scripts), rate_limit.rs, locks.rs, pubsub.rs, keys.rs (registry prefix & TTL §1.5)
│  ├─ db/                          # repository sqlx
│  │  └─ src/ { users.rs stores.rs products.rs orders.rs disputes.rs outbox.rs jobs.rs settings.rs strikes.rs audit.rs idempotency.rs geo_queries.rs }
│  ├─ services/                    # use-case (transaksi): checkout.rs, order_flow.rs, dispute_flow.rs, auth.rs, otp.rs, tokens.rs, integrity.rs, gps_risk.rs, media.rs
│  ├─ integrations/                # whatsapp.rs (Cloud API client + HMAC), fcm.rs, play_integrity.rs, s3.rs, sms.rs
│  ├─ worker/                      # runner.rs (SKIP LOCKED loop), handlers/{auto_cancel, reminders, complete_order, dispute_deadline, refund_check, outbox_sender, housekeeping}.rs
│  ├─ dto/                         # request/response serde + utoipa schema (dibagi ke OpenAPI)
│  └─ cli/                         # admin:create, settings:seed, jobs:run-once
└─ tests/                          # integrasi (sqlx::test), state_machine_props.rs, idor_matrix.rs, concurrency.rs
```

## 8.2 Flutter APK Pembeli — `mobile-buyer/` (applicationId `com.daridanke.buyer`)
```
mobile-buyer/
├─ pubspec.yaml
├─ android/app/build.gradle        # applicationId "com.daridanke.buyer"; signingConfig buyer.jks; minSdk 26
├─ android/app/src/main/AndroidManifest.xml   # ACCESS_FINE_LOCATION, INTERNET, POST_NOTIFICATIONS; allowBackup=false
├─ android/app/src/main/kotlin/.../MockLocationChannel.kt   # MethodChannel: isMockProvider, devOptions, root hints
├─ lib/
│  ├─ main.dart  app.dart
│  ├─ core/
│  │  ├─ config/ env.dart
│  │  ├─ network/ dio_client.dart  auth_interceptor.dart (refresh rotation)  headers_interceptor.dart (X-App-Id/Version/Device/Integrity)  error_mapper.dart  cert_pinning.dart
│  │  ├─ location/ gps_gate.dart (blocking logic)  location_service.dart  mock_detector.dart
│  │  ├─ integrity/ play_integrity_service.dart
│  │  ├─ storage/ secure_storage.dart
│  │  ├─ router/ app_router.dart (go_router + guard GPS & auth)
│  │  ├─ theme/  l10n/ (id)  utils/ (rupiah.dart, distance.dart)
│  │  └─ push/ fcm_service.dart
│  ├─ features/
│  │  ├─ gps_gate/        # blocking screens
│  │  ├─ auth/            # data/domain/presentation (register, otp, login, forgot)
│  │  ├─ discovery/       # beranda, filter radius, search, detail toko/produk
│  │  ├─ cart/  checkout/ # quote, alamat, place order, idempotency
│  │  ├─ orders/          # daftar, detail, timeline, cancel, handover_pin (FLAG_SECURE), confirm
│  │  ├─ disputes/        # form, upload bukti, status, refund confirm
│  │  ├─ reviews/  profile/ addresses/ notifications/
│  │  └─ shared/ (widgets, models)
│  └─ gen/ (openapi client / json_serializable)
└─ test/  integration_test/
```
State management: Riverpod; arsitektur per fitur `data / domain / presentation`; paket kunci: `dio`, `flutter_riverpod`, `go_router`, `geolocator`, `flutter_map`, `flutter_secure_storage`, `firebase_messaging`, `play_integrity` (via MethodChannel/paket resmi), `image_picker`, `json_serializable`, `freezed`, `flutter_windowmanager`/`FLAG_SECURE` via channel.

## 8.3 Flutter APK Penjual — `mobile-seller/` (applicationId `com.daridanke.seller`)
```
mobile-seller/
├─ pubspec.yaml
├─ android/app/build.gradle        # applicationId "com.daridanke.seller"; signingConfig seller.jks
├─ android/app/src/main/res/raw/new_order_alarm.mp3  # + notification channel IMPORTANCE_HIGH
├─ lib/
│  ├─ main.dart  app.dart
│  ├─ core/ { network/ (sama pola buyer, audience seller), location/ (mock_detector, gps_gate untuk dispatch/deliver), integrity/, storage/, router/, theme/, push/ (alarm channel), utils/ }
│  └─ features/
│     ├─ landing/         # homepage pra-login + CTA
│     ├─ auth/            # register wizard (4 langkah), otp, login, sesi
│     ├─ onboarding/      # peta titik toko, KYC upload, status review
│     ├─ store/           # profil, radius, buka/tutup, jam, ongkir & min order, lokasi
│     ├─ products/        # list, form CRUD, stok cepat, foto
│     ├─ orders/          # inbox real-time + alarm, detail, accept/reject, preparing, dispatch, deliver (PIN/QR scan), delivery-failed, cancel
│     ├─ disputes/        # tanggapi, refund mark-paid
│     ├─ dashboard/  strikes/  notifications/
│     └─ shared/
└─ test/  integration_test/
```

## 8.4 Web Svelte + TypeScript — `web/` (SvelteKit, adapter-node/static)
```
web/
├─ package.json  svelte.config.js  vite.config.ts  tailwind.config.ts  tsconfig.json  playwright.config.ts
├─ static/ { manifest.webmanifest, icons/, sw.js (PWA seller) }
├─ src/
│  ├─ app.html  app.css  hooks.server.ts   # session cookie, CSRF, security headers/CSP, audience guard per route group
│  ├─ lib/
│  │  ├─ api/ { client.ts (fetch wrapper, refresh, error mapper), types.ts (dari OpenAPI), seller.ts, admin.ts, auth.ts }
│  │  ├─ stores/ { session.ts, toast.ts, settings.ts }
│  │  ├─ components/ { ui/ (Button, Input, Modal, Table, Badge, Stepper), map/ (MapPicker.svelte, RadiusCircle.svelte), orders/ (OrderCard, Timeline, PinInput), common/ }
│  │  ├─ utils/ { rupiah.ts, date.ts, validation.ts (zod), geo.ts }
│  │  └─ guards.ts
│  └─ routes/
│     ├─ +layout.svelte  +page.svelte                 # landing seller (SSR/prerender)
│     ├─ (seller)/seller/
│     │   ├─ login/ register/ (wizard) forgot/
│     │   ├─ (app)/ +layout.svelte (guard SELLER)
│     │   │   ├─ dashboard/ orders/[id]/ products/ (new, [id]) store/ (radius, hours, fee, location) disputes/[id]/ notifications/ account/
│     ├─ (admin)/admin/
│     │   ├─ login/ mfa/
│     │   ├─ (app)/ +layout.svelte (guard ADMIN + permission)
│     │   │   ├─ dashboard/ stores/ (list, [id] review) buyers/ ([id]) orders/ ([id]) disputes/ ([id] mediasi) notifications/ (log WA) settings/ wa-templates/ categories/ admins/ audit/ reports/
│     ├─ o/[short_code]/+page.server.ts               # deep link order
│     └─ api/ (opsional BFF proxy ke Rust untuk cookie HttpOnly)
└─ tests/ (e2e Playwright: seller register→produk→terima pesanan; admin approve toko→mediasi)
```
Paket: `@sveltejs/kit`, `svelte`, `typescript`, `tailwindcss`, `zod`, `maplibre-gl`, `openapi-typescript`, `@playwright/test`, `vitest`.

## 8.5 Urutan Implementasi yang Disarankan untuk AI Generator
1. `infra/` (docker-compose Postgres+PostGIS+Redis+MinIO) → migrasi §5 → seed.
2. Backend: config, error, auth (OTP, token, integrity) → domain `order_state` + tes → geo/discovery → produk/toko → checkout & order flow → handover PIN → worker & outbox WA/FCM → sengketa/refund → admin → webhook → OpenAPI.
3. Web Admin + Web Seller (klien dari OpenAPI).
4. APK Penjual → APK Pembeli (klien dari OpenAPI).
5. Uji E2E lintas sistem: skenario happy path §3.1, auto-cancel, batal, PIN salah ×5, DELIVERY_FAILED, komplain→refund, mock GPS ditolak, token silang buyer/seller ditolak.
