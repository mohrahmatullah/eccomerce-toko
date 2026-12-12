## Gate 0 decisions
Keputusan pemilik 2026-12-12: (1) koordinat toko ke pembeli dibulatkan ~100 m; (2) cakupan: peta pencarian pembeli, pin toko + radius penjual, titik antar pada pesanan penjual, pin alamat/titik antar pembeli; (3) package peta BELUM boleh diunduh (kode menunggu persetujuan, tasks 0.2).

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | Melihat peta toko/produk terdekat, titik antar pesanan sendiri | Grant; toko di luar radius efektif atau bukan ACTIVE tidak muncul |
| BUYER | Melihat koordinat persis toko | Refuse (hanya `map_point` terkisi) |
| SELLER | Menetapkan pin dan radius tokonya | Grant (toko sendiri, IDOR 404) |
| SELLER | Melihat titik pembeli sebelum ACCEPTED | Refuse: hanya jarak; pin persis setelah ACCEPTED |
| Admin, anonim | Fitur peta | Tidak ada (tanpa endpoint baru) |

### Data model
Tidak ada tabel baru. Setting baru `store_map_precision_m` (int, default 100, rentang 50-1000) [DERIVED]. `map_point` dihitung saat query: `lat/lng` titik asli dibulatkan ke pusat sel kisi sebesar `store_map_precision_m` (deterministik, bukan jitter acak, agar rata-rata permintaan berulang tidak mengungkap titik asli). Jarak dan kelayakan radius tetap dari titik asli.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| `GET /buyer/discover/stores` | tambah `map_point {lat,lng}` per kartu | AuthBuyer | aditif; hanya toko ACTIVE dalam radius efektif |
| `GET /buyer/discover/products` | kartu produk memuat `store.map_point` | AuthBuyer | sama; pin toko pemilik produk |
| `GET /buyer/orders/{id}` | tambah `delivery_point` | AuthBuyer | titik antar milik pembeli sendiri |
| `GET /seller/store` | tambah `location {lat,lng}` | AuthSeller | titik toko milik sendiri (pin picker) |
| `PUT /seller/store/location` (sudah ada) | pin dari peta | AuthSeller | validasi server tidak berubah; di APK GPS wajib dan mock ditolak |
| `GET /seller/orders/{id}` (sudah ada) | `delivery_point` | AuthSeller | tidak ada sebelum ACCEPTED, titik persis setelahnya (perilaku lama, kini dijaga tes C10) |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | koordinat di luar rentang atau NaN pada pin toko |
| 403 | `GPS_MOCK_DETECTED` | (pesan yang sudah ada) | pin lewat "Gunakan lokasi saya" dari lokasi palsu |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | pesanan atau toko milik orang lain |

### Events
Tidak ada event baru.

### Test data per scenario step
Seed toko di sekitar (-6.2001, 106.8166): satu ACTIVE dalam radius, satu ACTIVE di luar radius, satu SUSPENDED; toko dengan koordinat persis yang diketahui untuk menguji bahwa respons tidak memuatnya.

### Design system
- Styling approach: Flutter `ThemeData` + `AppTokens` (dihasilkan); tidak ada hex mentah; reference: `design-system/daridanke/mockups.html` (layar baru ditambahkan 2026-12-12) dan MASTER.md.
- Shared components: `core/map/DdkMap` (tile, atribusi, kontrol zoom, tombol pusatkan), `StorePin`, `RadiusCircle`, `MapPinPicker`, `StoreMapSheet`. Warna pin tidak sendirian: bentuk + label (toko buka = pin penuh, tutup = pin kosong + teks) untuk WCAG dan buta warna. Oranye hanya untuk aksi utama (bukan pin).
- Pedoman UX terverifikasi (ui-ux-pro-max, domain ux): peta wajib punya padanan teks + daftar yang mengikuti filter; simbol bukan warna saja; klaster pin padat; gerak kamera menghormati reduce-motion.

### Screens (mobile only)
| Platform | Role | Screen | Element ids | States | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | Beranda mode peta | `discovery_view_toggle`, `discovery_map`, `map_store_pin_{id}`, `map_store_sheet`, `map_recenter_button`, `map_attribution` | loading, kosong ("Belum ada toko di radius ini"), galat tile | koordinat persis tidak ada | lokasi (sudah dijaga GPS gate) | tile gagal: pesan + tombol "Lihat daftar"; daftar tetap berfungsi dari cache |
| android | BUYER | Checkout pin alamat | `address_map_picker`, `address_map_confirm` | selisih GPS-alamat > `address_gps_mismatch_m` meminta konfirmasi | | lokasi | pin manual tetap bisa, tanpa tile tampil grid kosong + koordinat |
| android | BUYER | Detail pesanan peta | `order_map` | dari ACCEPTED | PIN tidak pernah di peta | | cache titik terakhir |
| android | SELLER | Wizard langkah 3 dan Toko | `store_map_picker`, `store_use_my_location`, `store_radius_circle` | pin belum dipilih, radius di luar batas | lat/lng teks dihapus dari UI | lokasi, mock ditolak | tanpa tile: tetap bisa memakai GPS |
| android | SELLER | Detail pesanan | `order_buyer_map` | sebelum ACCEPTED: hanya jarak | titik persis dan alamat sampai ACCEPTED | | |

### Device journey (mobile only)
1. Pembeli membuka Beranda di android, mengetuk "Peta", harus melihat titiknya, lingkaran radius, pin toko; mengetuk pin membuka kartu toko; mengetuk kartu membuka detail toko.
2. Penjual membuka Toko, menggeser pin dan mengubah radius, harus melihat lingkaran mengikuti dan setelah simpan titik tersimpan.
3. Penjual membuka pesanan PENDING_SELLER, harus melihat jarak tanpa pin; setelah terima, pin titik antar muncul.

### Build & release (mobile only)
Tidak berubah. Tile via `--dart-define=MAP_TILE_URL=...` (bawaan OSM hanya flavor `dev`; `staging` dan `prod` wajib mengisi sumber berizin [VERIFY]). Header User-Agent berisi app id sesuai kebijakan OSM. Atribusi "© OpenStreetMap contributors" selalu tampil.

### Browser journey
Tidak ada (web di luar cakupan).

### Open questions
None. (Package dan sumber tile produksi ditandai [VERIFY] di tasks 0.2 dan 0.3 sebagai aksi pemilik.)
