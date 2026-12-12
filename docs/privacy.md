# Privasi dan retensi data (PRV-01..PRV-04)

| Kebutuhan | Implementasi | Pengaturan (`system_settings`) |
|---|---|---|
| Persetujuan berversi | `consent_log`; `GET/POST /me/consents`; pembeli tanpa versi terkini ditolak 403 `CONSENT_REQUIRED` oleh extractor `AuthBuyer` | `tos_version`, `privacy_version` |
| Ekspor data | `POST /me/export` (1 per cooldown) -> job `EXPORT_USER_DATA` -> JSON di S3 privat; `GET /me/export/{id}` memberi URL ≤ 60 dtk; kedaluwarsa 410 `EXPORT_EXPIRED` | `export_cooldown_hours`, `export_file_ttl_hours` |
| Hapus akun | `DELETE /me` menganonimkan seketika dan mengantre `ANONYMISE_USER` (scrub snapshot order, titik antar, titik anomali GPS; jumlah transaksi, ulasan, strike, hash blacklist dipertahankan) | - |
| Retensi bukti sengketa | job harian `PURGE_DISPUTE_EVIDENCE` melepas bukti sejak keputusan; berkas dibersihkan `PURGE_ORPHAN_MEDIA` | `retention_dispute_evidence_months` (24) |
| Retensi KYC | job harian `PURGE_KYC` menghapus dokumen KTP/selfie dan NIK terenkripsi sejak `stores.closed_at`; `ktp_hash` dipertahankan | `retention_kyc_months` (24) |
| Log audit | tidak pernah dihapus sebelum umur tertentu (tabel append-only) | `retention_audit_years` (5) |
| DPO | tampil di layar Bantuan dari `/public/config` | `dpo_contact` [VERIFY: diisi pemilik] |
| Insiden | `docs/runbooks/data-incident.md`, diperiksa `scripts/check-runbooks.sh` | - |

Pengguna lama tanpa catatan `consent_log` dianggap telah menyetujui versi dasar "1" [DERIVED]; menaikkan
`tos_version`/`privacy_version` mewajibkan persetujuan ulang.
