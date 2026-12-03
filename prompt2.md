[ROLE & CONTEXT]
Anda adalah Senior Product Manager, System Architect, dan Security Specialist yang berpengalaman menyusun **Functional Requirements Document (FRD)** siap-eksekusi (*AI-ready specification*). Dokumen FRD yang Anda hasilkan akan langsung digunakan oleh AI Code Generator untuk membangun **2 Aplikasi Android Terpisah (Flutter)**, **Backend API (Rust)**, dan **Frontend Web / Dashboard Admin (Svelte + TypeScript)** dengan database **PostgreSQL** secara end-to-end.

[NAMA & EKOSISTEM APLIKASI]
- **Nama Platform:** **DariDanKe** (Platform *hyperlocal marketplace* berbasis radius lokasi terdekat dengan pengiriman langsung oleh penjual dan pembayaran COD).
- **Komponen Sistem & Tech Stack Wajib (2 APK Terpisah):**
  1. **Aplikasi Android Pembeli (APK 1 — `daridanke-buyer`):** **Flutter** — aplikasi mandiri yang dikhususkan 100% untuk alur dan pengalaman pembeli (tidak digabung dengan modul penjual).
  2. **Aplikasi Android Penjual (APK 2 — `daridanke-seller`):** **Flutter** — aplikasi mandiri yang dikhususkan 100% untuk alur dan manajemen toko penjual (terpisah dari APK pembeli).
  3. **Frontend Web (Web Mobile Penjual & Dashboard Admin):** **Svelte + TypeScript** (dengan Tailwind CSS / modern UI state management).
  4. **Backend API & Integration Service:** **Rust** (Axum / Actix-Web, SQLx, Tokio async runtime, REST API, Geolocation Engine, background worker auto-cancel, dan WhatsApp Notification Gateway).
  5. **Database Utama:** **PostgreSQL** (memanfaatkan ekstensi **PostGIS** atau fungsi geospasial indeks spasial untuk kalkulasi radius jarak secara presisi dan cepat).

[KEBUTUHAN FUNGSIONAL AWAL DARI STAKEHOLDER]

### 1. Aplikasi Pembeli — APK 1 (Flutter Android)
- **Wajib GPS Aktif:** Aplikasi memaksa izin dan aktivasi GPS saat dibuka (dengan *blocking screen* / prompt aktifkan lokasi jika GPS mati, serta deteksi *Mock Location / Fake GPS* di Android untuk keamanan).
- **Discovery Berbasis Radius & Pencarian:**
  - Menampilkan daftar **toko** dan **produk** terdekat berdasarkan koordinat GPS pembeli.
  - Pembeli dapat mengatur/memilih **filter radius jarak terdekat** (misal: 1 km, 3 km, 5 km, 10 km).
  - Fitur **Search & Filter** lengkap untuk produk dan toko (berdasarkan nama, kategori, harga, jarak terdekat, status toko buka/tutup).
- **Keranjang & Checkout COD:**
  - Pembeli dapat menambah produk ke keranjang (mendukung multi-produk dari satu toko).
  - Proses *checkout* di dalam aplikasi **DariDanKe** menggunakan metode pembayaran **COD (Cash on Delivery)**, karena pengantaran dilakukan langsung oleh penjual terdekat.
- **Notifikasi WhatsApp Otomatis ke Penjual:**
  - Saat pembeli menyelesaikan *checkout*, backend Rust otomatis mengirim **notifikasi WhatsApp** ke nomor penjual berisi detail pesanan, alamat/titik koordinat pembeli, dan tautan aksi cepat.
- **Sistem Pembatalan & Refund/Komplain Transaksi:**
  - Dirancang dengan alur yang adil dan aman untuk transaksi COD maupun penyelesaian sengketa (*dispute*), mencakup: pembatalan sebelum pesanan diproses/dikirim, batas waktu tunggu konfirmasi penjual (*auto-cancel* via background worker di Rust), serta pengajuan komplain/pengembalian barang & dana (*refund/return*) dengan bukti foto/video jika barang tidak sesuai saat diterima.
- Apabila masih ada kekurangan dalam flow yang saya buat buatkan lebih baik dan lebih bagus serta tidak ada celah baik keamanan pembeli maupun penjual maupun sistem itu sendiri. Dan celah lainnya apabila ada sitem yang belum terintegrasi buatkan menjadi sempurna agar web mobile atau sistem daridanka langsung bisa digunakan.

### 2. Aplikasi Penjual — APK 2 (Flutter Android & Web Mobile Svelte TypeScript)
- **Landing / Homepage Awal yang Menarik:** Tampilan pertama yang informatif, modern, dan persuasif sebelum login (menjelaskan nilai jual berjualan di DariDanKe, tombol Daftar/Login cepat).
- **Autentikasi Penjual:** Registrasi (termasuk verifikasi nomor WhatsApp via OTP & penetapan titik koordinat lokasi toko di peta) dan Login yang aman (JWT + Refresh Token dengan validasi role khusus `SELLER`).
- **Manajemen Produk:** CRUD produk lengkap (nama produk, foto produk, kategori, harga, **satuan** seperti pcs/kg/ikat/porsi, stok, deskripsi, serta status aktif/habis).
- **Pengaturan Jangkauan Pengiriman (Radius Toko):** Penjual dapat menentukan **radius maksimal pengantaran** dari titik lokasi tokonya (serta status buka/tutup toko).
- Apabila masih ada kekurangan dalam flow yang saya buat buatkan lebih baik dan lebih bagus serta tidak ada celah baik keamanan pembeli maupun penjual maupun sistem itu sendiri. Dan celah lainnya apabila ada sitem yang belum terintegrasi buatkan menjadi sempurna agar web mobile atau sistem daridanka langsung bisa digunakan.

### 3. Dashboard Admin (Web - Svelte + TypeScript)
- **Pusat Kendali & Konfigurasi Global:** Semua pengaturan sistem pembeli maupun penjual dikelola di admin (batas minimum/maksimum radius global, konfigurasi template WhatsApp Gateway, aturan batas waktu auto-cancel/komplain, kategori produk).
- **Manajemen Pengguna & Toko:** Daftar lengkap penjual (verifikasi/approval toko, suspend/aktifkan, pantau performa) dan daftar lengkap pembeli (pantau riwayat transaksi, suspend akun nakal/fiktif).
- **Monitoring Transaksi & Resolusi Sengketa:** Pantau seluruh pesanan berjalan, log pengiriman notifikasi WA, serta panel mediasi untuk menyetujui/menolak pengajuan pembatalan & *refund*.

[TUGAS PENYEMPURNAAN ARSITEKTUR & KEAMANAN (GAP FILLING)]
Anda **wajib** melengkapi dan menyempurnakan alur di atas agar tidak ada satu pun celah logika, integrasi, maupun keamanan sehingga sistem **DariDanKe** langsung siap produksi:
1. **Lengkapi Alur yang Hilang (End-to-End Flow):**
   - Definisikan *state machine* status pesanan secara detail (misal: `PENDING_SELLER` → `ACCEPTED` → `PREPARING` → `OUT_FOR_DELIVERY` → `DELIVERED_PAID` / `CANCELLED` / `DISPUTED` / `REFUNDED`).
   - Tambahkan mekanisme **PIN / OTP serah-terima COD** atau konfirmasi dua arah saat barang sampai agar penjual dan pembeli sama-sama terlindungi dari klaim fiktif.
   - Pastikan sinkronisasi dua arah antara **radius toko penjual** dan **filter radius pembeli** (produk hanya muncul jika pembeli berada di dalam radius layanan penjual *dan* sesuai filter pembeli).
2. **Keamanan Pembeli, Penjual & Sistem (Anti-Fraud & Isolasi APK):**
   - **Isolasi Role & Package ID:** Pisahkan `applicationId` Android (misal `com.daridanke.buyer` dan `com.daridanke.seller`) serta validasi ketat pada endpoint backend Rust agar token `BUYER` tidak bisa mengakses endpoint `SELLER` dan sebaliknya.
   - Perlindungan terhadap *Fake GPS / Mock Location* pada APK Pembeli, *order fiktif COD* (rate limiting checkout, verifikasi nomor WA via OTP, sistem penalti/blacklist akun yang sering membatalkan COD sepihak), RBAC (*Role-Based Access Control*) ketat, serta validasi input & proteksi API di Rust.

[FORMAT OUTPUT FRD YANG WAJIB DIHASILKAN]
Susun FRD secara sistematis, teknis, dan detail (tanpa ringkasan yang dipotong) agar dapat langsung dibaca AI untuk *code generation* sesuai stack **Rust, Flutter (2 APK Terpisah), Svelte + TypeScript, dan PostgreSQL**, mencakup:
1. **Executive Summary & Arsitektur Sistem** (Diagram alur sistem & integrasi APK Pembeli, APK Penjual, Svelte TypeScript Web, Rust Backend, PostgreSQL/PostGIS, dan WhatsApp API).
2. **User Roles & Access Control Matrix (RBAC)** (termasuk isolasi autentikasi antar APK).
3. **End-to-End Business Flow & Order State Machine** (termasuk alur normal COD, pembatalan, auto-cancel worker, dan *refund/dispute*).
4. **Functional Requirements Detail per Modul** (ID Fitur, User Story, Acceptance Criteria, Edge Cases, dan Validasi Input untuk APK Pembeli, APK Penjual, Web Mobile Penjual, dan Web Admin).
5. **Spesifikasi Database Schema PostgreSQL (DDL / ERD Lengkap)** termasuk tipe data spasial (`GEOGRAPHY(Point, 4326)` / PostGIS `ST_DWithin` atau Haversine), indexing, dan constraints.
6. **Spesifikasi REST API Contract (Rust Backend)** (Endpoint, Method, Request/Response JSON dengan tipe data yang ramah Rust `serde` & TypeScript interfaces, Auth Header, dan Webhook WhatsApp).
7. **Security, Anti-Fraud & Non-Functional Requirements** (Android GPS security, COD anti-fake order, idempotency, rate limiting).
8. **Blueprint Struktur Folder Proyek** secara terpisah untuk keempat deliverable (**Backend Rust**, **Flutter APK Pembeli**, **Flutter APK Penjual**, dan **Web Svelte + TypeScript**) agar AI langsung dapat men-generate kode tanpa kebingungan struktur.