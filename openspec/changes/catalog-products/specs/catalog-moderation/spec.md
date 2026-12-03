## ADDED Requirements

### Requirement: Moderasi barang terlarang
**FRD**: SEC-28
Sistem SHALL menolak produk pada kategori `is_prohibited=true`, dan menandai `moderation_flag=true` pada produk yang nama atau deskripsinya memuat kata dari setting admin `prohibited_keywords` (case-insensitive, `unaccent`); produk bertanda SHALL tidak tampil di discovery sampai admin membersihkan flag. Daftar kata awal kosong dan diisi pemilik sebelum go-live `[VERIFY]` (frd-review A6).

#### Scenario: Kata terlarang ditandai
- **WHEN** penjual menyimpan produk dengan nama memuat kata dari `prohibited_keywords`
- **THEN** produk tersimpan dengan `moderation_flag=true` dan penjual melihat "Produk menunggu moderasi."
- **E2E**: catalog-products-C07 (playwright; api)

#### Scenario: Kategori terlarang dipilih
- **WHEN** penjual memilih kategori `is_prohibited=true`
- **THEN** 422 `PROHIBITED_CATEGORY` "Kategori ini tidak diperbolehkan." [DERIVED code] dan produk tidak dibuat
- **E2E**: catalog-products-N05 (playwright; api)
