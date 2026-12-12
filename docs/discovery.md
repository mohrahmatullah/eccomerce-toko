# Discovery radius (BUY-DISC-01..04)

Endpoint pembeli (token `aud=daridanke-buyer`; token penjual/admin ditolak `403 FORBIDDEN_ROLE`, tanpa token `401`):

| Rute | Catatan |
|---|---|
| `GET /buyer/discover/stores` | `lat,lng,radius_m,q,category_id,min_rating,open_only,sort(distance\|rating),cursor,limit` |
| `GET /buyer/discover/products` | + `min_price,max_price`, `sort(distance\|price_asc\|price_desc\|newest)` |
| `GET /buyer/stores/{id}` , `/products` , `/reviews` | 404 bila di luar radius efektif toko (ulasan: baca saja) |
| `GET /buyer/products/{id}` | `is_available`, `stock_hint` ("Tersisa N" bila stok dilacak ≤ 5) |

Aturan `eligible` (FRD §3.6) dihitung di PostGIS pada **setiap** permintaan: toko `ACTIVE`, `delivery_radius_m >= radius_global_min_m`, dan titik pembeli di dalam `LEAST(delivery_radius_m, radius_global_max_m)` DAN di dalam filter pembeli (`ST_DWithin` dua kali, indeks GiST `stores_loc_gix`). Jarak dibulatkan ke atas 10 m. Produk tampil bila aktif, tidak ditandai moderasi, dan stok > 0 atau `track_stock=false`. Keyset: kunci `(jarak|harga|waktu, id)`; 20 item per halaman, maks 50.

Cache `disc:{geohash7}:{radius}:{filterhash}` (TTL 30 dtk ± 10%) hanya berisi **ID kandidat** toko (dihitung dengan margin 300 m agar semua titik dalam satu sel geohash7 tetap benar). Kelayakan, jarak, harga, dan stok tidak pernah diambil dari cache; Redis mati menurunkan ke hitung penuh dari DB. Metrik `/metrics`: `disc_cache_hit_total`, `disc_cache_miss_total`; alert hit-ratio < 50% di `infra/prometheus/alerts.yml`.

Batas laju 60/menit per pengguna (`policies::DISCOVERY`, GCRA: 1 slot pulih per detik). `is_mock=true` ditegakkan menurut `mock_gps_policy` (BLOCK → `403 MOCK_LOCATION_DETECTED`, event `MOCK_FLAG` dicatat).

Setting: `buyer_radius_options_m`, `radius_global_min_m`, `radius_global_max_m`, `mock_gps_policy`, `allow_non_id`, `seller_offline_after_min`. Anggaran performa (FRD §7.5): `bash infra/k6/run-discovery.sh`, hasil terakhir di `infra/k6/results/discovery-radius.txt`.
