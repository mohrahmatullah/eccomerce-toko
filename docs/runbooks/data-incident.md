# Runbook insiden data pribadi

Dasar: UU PDP No. 27/2022, FRD §7.6. Berlaku untuk dugaan kebocoran, akses tanpa izin, kehilangan, atau
perubahan data pribadi pengguna (nama, telepon, alamat, titik antar, dokumen KYC, bukti sengketa).

## Batas waktu
Pemberitahuan tertulis kepada subjek data terdampak dan lembaga berwenang paling lambat **3×24 jam** sejak
insiden diketahui. Jam dihitung dari waktu pertama petugas mengonfirmasi dugaan, bukan dari akhir investigasi.

## Penanggung jawab
| Peran | Tanggung jawab | Orang |
|---|---|---|
| Penanggung jawab insiden (on-call SRE) | menahan, mengumpulkan bukti, mencatat linimasa | [VERIFY: pemilik mengisi nama dan kontak] |
| DPO | menilai dampak, memutuskan pemberitahuan, kontak lembaga berwenang | [VERIFY: sama dengan `dpo_contact`] |
| Pemilik produk | menyetujui teks pemberitahuan publik | [VERIFY] |

## Langkah
1. **Tahan** (0-4 jam): cabut kredensial/kunci yang terdampak (rotasi `JWT_SIGNING_KEYS`, `KEK_KEYS`, kunci S3), blokir
   akses yang dipakai penyerang, aktifkan `maintenance_mode` bila perlu. Jangan menghapus log.
2. **Kumpulkan bukti**: log aplikasi (tanpa PII), `admin_audit_logs`, `order_status_history`, log akses S3, jam kejadian.
3. **Nilai dampak** (hari ke-1): jenis data, jumlah subjek, apakah KYC/PIN/lokasi terlibat, risiko bagi subjek.
   Data PIN serah-terima tidak pernah di log; bila PIN terbukti bocor, terbitkan ulang PIN order aktif.
4. **Putuskan pemberitahuan** (paling lambat hari ke-2): DPO memutuskan; bila ada risiko bagi subjek, pemberitahuan wajib.
5. **Beritahu** (sebelum 3×24 jam): subjek terdampak lewat aplikasi (FCM) dan kanal resmi; lembaga berwenang secara tertulis.
   Isi: apa yang terjadi, data apa, dampak yang mungkin, langkah yang sudah diambil, kontak DPO. Pesan WhatsApp tidak
   memuat PIN, token, atau nomor telepon pembeli (SYS-02).
6. **Pulihkan dan tutup**: perbaiki akar masalah, uji, catat pelajaran, perbarui runbook. Simpan catatan insiden minimal
   `retention_audit_years` (5 tahun).

## Pencegahan terkait
- Ekspor data hanya milik pemintanya dan berumur `export_file_ttl_hours`; URL unduhan ≤ 60 detik.
- Anonimisasi akun terhapus (`ANONYMISE_USER`), retensi bukti sengketa dan KYC (`PURGE_DISPUTE_EVIDENCE`, `PURGE_KYC`).
- Lokasi pembeli hanya di order, alamat tersimpan, dan peristiwa anomali integritas (`gps_integrity_events`).
