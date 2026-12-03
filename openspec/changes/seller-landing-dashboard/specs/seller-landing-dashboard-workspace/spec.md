## ADDED Requirements

### Requirement: Dashboard penjual
Sistem SHALL menyediakan `GET /seller/dashboard?period=` dan halaman web serta layar APK berisi pesanan hari ini, pendapatan tunai, tingkat penerimaan, rating, strike aktif, dan peringatan; data SHALL selalu dibatasi pada toko dalam token, dan toko yang belum ACTIVE SHALL hanya menampilkan status verifikasi.
**FRD**: SEL-DASH-01

#### Scenario: Dashboard web terisi
- **WHEN** penjual dengan 3 order uji membuka `/seller/dashboard`
- **THEN** lima metrik sesuai fixture dan peringatan strike tampil
- **E2E**: seller-landing-dashboard-C02 (playwright; web)

#### Scenario: Dashboard APK terisi
- **WHEN** penjual login di APK dan membuka Dashboard
- **THEN** `dashboard_orders_today` dan `dashboard_cash_today` menampilkan nilai fixture
- **E2E**: seller-landing-dashboard-C07 (maestro; android)

#### Scenario: Penjual baru tanpa order
- **WHEN** penjual tanpa order membuka dashboard
- **THEN** semua metrik tampil 0 tanpa error
- **E2E**: seller-landing-dashboard-E03 (playwright; web)

#### Scenario: Toko menunggu verifikasi
- **WHEN** penjual berstatus toko `PENDING_REVIEW` membuka dashboard
- **THEN** halaman menampilkan status verifikasi dan tidak menampilkan kartu metrik
- **E2E**: seller-landing-dashboard-E04 (playwright; web)

#### Scenario: Periode tidak valid
- **WHEN** penjual memanggil dashboard dengan `period=1y` atau nilai berisi SQL
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Input tidak valid." dan tidak membaca data
- **E2E**: seller-landing-dashboard-N03, seller-landing-dashboard-M04 (playwright; api)

#### Scenario: Token pembeli ditolak
- **WHEN** token pembeli memanggil `GET /seller/dashboard`
- **THEN** sistem menolak dengan 403 `FORBIDDEN_ROLE` "Anda tidak memiliki izin untuk tindakan ini." dan tidak mengembalikan data
- **E2E**: seller-landing-dashboard-N01 (playwright; api)

#### Scenario: Parameter toko lain diabaikan
- **WHEN** penjual menambahkan `store_id` toko lain pada query dashboard
- **THEN** respons tetap memuat data tokonya sendiri
- **E2E**: seller-landing-dashboard-M03 (playwright; api)

### Requirement: Pusat notifikasi dan pengaturan suara
Sistem SHALL menampilkan daftar notifikasi penjual (dari `notification_outbox`, `to_user_id` = pemanggil), menandai dibaca hanya untuk miliknya, menyimpan pengaturan suara secara lokal di perangkat, dan menyediakan UI langganan Web Push dengan petunjuk saat izin ditolak.
**FRD**: SEL-NTF-01

#### Scenario: Daftar dan tandai dibaca di web
- **WHEN** penjual membuka `/seller/notifications` dan menandai satu item
- **THEN** item bertanda dibaca dan `notification_reads` bertambah satu
- **E2E**: seller-landing-dashboard-C03 (playwright; web)

#### Scenario: Suara tersimpan
- **WHEN** penjual mematikan suara lalu memuat ulang halaman
- **THEN** toggle tetap mati
- **E2E**: seller-landing-dashboard-C04 (playwright; web)

#### Scenario: Notifikasi dan suara di APK
- **WHEN** penjual menandai satu item dan mengubah `notif_sound_picker`, lalu memulai ulang app
- **THEN** penanda dibaca dan pilihan suara tetap ada
- **E2E**: seller-landing-dashboard-C08 (maestro; android)

#### Scenario: Izin push ditolak
- **WHEN** penjual menekan "Aktifkan notifikasi" lalu menolak izin browser
- **THEN** halaman menampilkan petunjuk "Izin notifikasi ditolak" dan tidak membuat langganan
- **E2E**: seller-landing-dashboard-E05 (playwright; web)

#### Scenario: Menandai notifikasi milik orang lain
- **WHEN** penjual memanggil `POST /seller/notifications/{id}/read` untuk id milik penjual lain
- **THEN** sistem menolak dengan 404 `NOT_FOUND` "Data tidak ditemukan." dan tidak mengubah apa pun
- **E2E**: seller-landing-dashboard-N05 (playwright; api)

#### Scenario: Token pembeli membaca notifikasi
- **WHEN** token pembeli memanggil `GET /seller/notifications`
- **THEN** sistem menolak dengan 403 `FORBIDDEN_ROLE` dan tidak mengembalikan data
- **E2E**: seller-landing-dashboard-M01 (playwright; api)

### Requirement: Halaman sesi web penjual dan guard rute
Sistem SHALL menyediakan halaman `/seller/login` dan `/seller/forgot` sebagai UI atas endpoint auth penjual, mengarahkan pengguna tanpa sesi dari rute terproteksi ke login, dan menolak akun bukan SELLER atau sesi admin.
**FRD**: SEL-AUTH-02 (sisi UI web), SEL-AUTH-04 (sisi UI) [DERIVED]

#### Scenario: Login penjual
- **WHEN** penjual mengisi nomor dan password benar di `/seller/login`
- **THEN** pengguna diarahkan ke `/seller/dashboard`
- **E2E**: seller-landing-dashboard-C05 (playwright; web)

#### Scenario: Tanpa sesi
- **WHEN** pengunjung membuka `/seller/dashboard` tanpa login
- **THEN** pengunjung diarahkan ke `/seller/login` dan tidak ada data tampil
- **E2E**: seller-landing-dashboard-N02 (playwright; web)

#### Scenario: Akun pembeli di halaman penjual
- **WHEN** akun pembeli login di `/seller/login`
- **THEN** halaman menampilkan 403 `ROLE_MISMATCH` "Akun ini bukan akun penjual." dan tidak membuat sesi
- **E2E**: seller-landing-dashboard-N04 (playwright; web)

#### Scenario: Sesi admin di rute penjual
- **WHEN** pengguna ber-cookie admin membuka `/seller/dashboard`
- **THEN** sistem menolak dengan 403 `AUDIENCE_MISMATCH` "Sesi tidak berlaku untuk aplikasi ini."
- **E2E**: seller-landing-dashboard-M02 (playwright; web)
