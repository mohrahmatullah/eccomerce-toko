## ADDED Requirements

### Requirement: Ulasan pembeli terverifikasi
Sistem SHALL mengizinkan pembeli mengulas satu kali per order miliknya dengan rating 1–5 dan komentar ≤ 500 karakter (disanitasi), hanya setelah status `DELIVERED_PAID` atau `COMPLETED`, menghitung ulang `stores.rating_avg` dan `rating_count` dalam transaksi yang sama, dan menolak peran selain BUYER.
**FRD**: BUY-RVW-01

#### Scenario: Kirim ulasan
- **WHEN** pembeli memberi 4 bintang dan komentar pada order `COMPLETED` miliknya
- **THEN** ulasan tersimpan, rating toko dihitung ulang dan tombol ulasan hilang
- **E2E**: buyer-profile-reviews-privacy-C03 (maestro; android)

#### Scenario: Rating atau komentar tidak valid
- **WHEN** pembeli mengirim rating 0 atau komentar 501 karakter
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Input tidak valid." dan tidak membuat ulasan
- **E2E**: buyer-profile-reviews-privacy-N01 (playwright; api)

#### Scenario: Order belum selesai
- **WHEN** pembeli mengulas order berstatus `PREPARING`
- **THEN** sistem menolak dengan 409 `INVALID_STATE_TRANSITION` "Pesanan belum dapat diulas." dan tidak membuat ulasan
- **E2E**: buyer-profile-reviews-privacy-N02 (playwright; api)

#### Scenario: Ulasan kedua
- **WHEN** pembeli mengulas order yang sudah diulas
- **THEN** sistem menolak dengan 409 `ALREADY_EXISTS` "Data sudah ada." dan hanya satu ulasan tersimpan
- **E2E**: buyer-profile-reviews-privacy-N03 (playwright; api)

#### Scenario: Order pembeli lain
- **WHEN** pembeli mengulas order milik pembeli lain
- **THEN** sistem menolak dengan 404 `NOT_FOUND` "Data tidak ditemukan." dan tidak membuat ulasan
- **E2E**: buyer-profile-reviews-privacy-N04 (playwright; api)

#### Scenario: Komentar berisi HTML
- **WHEN** pembeli mengirim komentar berisi tag HTML dan karakter kontrol
- **THEN** komentar tersimpan dan ditampilkan dalam bentuk tersanitasi
- **E2E**: buyer-profile-reviews-privacy-E01 (playwright; api)

#### Scenario: Penjual mengulas
- **WHEN** token penjual memanggil `POST /buyer/orders/{id}/review`
- **THEN** sistem menolak dengan 403 `FORBIDDEN_ROLE` "Anda tidak memiliki izin untuk tindakan ini." dan tidak membuat ulasan
- **E2E**: buyer-profile-reviews-privacy-M01 (playwright; api)

### Requirement: Moderasi ulasan oleh admin
Sistem SHALL mengizinkan hanya SUPER_ADMIN dan OPS_ADMIN menyembunyikan atau menampilkan ulasan [DERIVED: peran], mengecualikan ulasan tersembunyi dari daftar dan agregat, dan menulis audit.
**FRD**: BUY-RVW-01 (dapat disembunyikan admin) [DERIVED: endpoint]

#### Scenario: Sembunyikan ulasan
- **WHEN** OPS_ADMIN menyembunyikan satu dari dua ulasan toko
- **THEN** status "Tersembunyi" tampil dan rating toko dihitung ulang dari ulasan yang tersisa
- **E2E**: buyer-profile-reviews-privacy-C04 (playwright; web)

#### Scenario: Ulasan tersembunyi tidak tampil
- **WHEN** pembeli membuka `GET /buyer/stores/{id}/reviews`
- **THEN** ulasan tersembunyi tidak ada di daftar
- **E2E**: buyer-profile-reviews-privacy-E02 (playwright; api)

#### Scenario: Ulasan terakhir disembunyikan
- **WHEN** satu-satunya ulasan toko disembunyikan
- **THEN** `rating_avg` menjadi null dan `rating_count` 0
- **E2E**: buyer-profile-reviews-privacy-E03 (playwright; api)

#### Scenario: Peran tanpa hak
- **WHEN** DISPUTE_MEDIATOR membuka `/admin/reviews` atau memanggil hide
- **THEN** halaman dan API menolak dengan 403 `FORBIDDEN_ROLE` dan ulasan tidak berubah
- **E2E**: buyer-profile-reviews-privacy-M02 (playwright; web)
