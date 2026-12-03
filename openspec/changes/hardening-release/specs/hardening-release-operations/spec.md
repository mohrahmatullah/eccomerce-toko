## ADDED Requirements

### Requirement: Pipeline build dan rilis bertanda tangan terpisah (NFR-11)
CI SHALL membangun AAB rilis kedua aplikasi dengan keystore berbeda dari secret CI, menjalankan Maestro di emulator, dan SHALL gagal bila ada keystore, profil, atau kunci API di repo.
**FRD**: §7.5 CI/CD, SEC-40 [DERIVED: id NFR-11]

#### Scenario: Dua AAB tertanda
- **WHEN** pipeline rilis berjalan dengan secret CI
- **THEN** dua AAB terbentuk dengan sertifikat berbeda dan Maestro lulus di emulator
- **E2E**: hardening-release-C12 (ci-script; ci)

### Requirement: Zero-downtime dan keandalan data (NFR-02, NFR-04)
Migrasi SHALL kompatibel mundur sehingga biner versi lama berjalan pada skema baru; saat Redis mati sistem SHALL turun ke DB (discovery tetap berfungsi) dan limit kritis OTP/PIN/login SHALL fail-closed; backup SHALL dapat dipulihkan ke DB kosong (RPO ≤ 15 mnt, RTO ≤ 2 jam, uji pemulihan bulanan).
**FRD**: §7.5 Ketersediaan, §7.5 Keandalan, §1.5

#### Scenario: Biner lama di skema baru
- **WHEN** CI menjalankan suite lama terhadap skema hasil migrasi terbaru
- **THEN** suite lulus
- **E2E**: hardening-release-E07 (ci-script; ci)

#### Scenario: Redis mati
- **WHEN** Redis dihentikan lalu pembeli melakukan discovery dan peminta OTP mencoba mengirim
- **THEN** discovery tetap mengembalikan hasil dari DB dan permintaan OTP ditolak 429 `RATE_LIMITED` "Terlalu banyak permintaan. Coba lagi nanti." [ASSUMPTION kode fail-closed]
- **E2E**: hardening-release-E08 (playwright; api)

#### Scenario: Pemulihan backup
- **WHEN** skrip drill memulihkan backup uji ke DB kosong
- **THEN** jumlah baris tabel kunci sama dengan sumber (verifikasi lapangan `NEEDS-HUMAN`)
- **E2E**: hardening-release-E10 (ci-script; ci)

### Requirement: Checklist go-live (GOLIVE-01)
`scripts/check-golive.sh` SHALL memverifikasi butir otomatis §7.7 (env tanpa default rahasia, Redis `maxmemory-policy allkeys-lru` + AOF `everysec`, template WA berstatus disetujui, SUPER_ADMIN ada, seed kategori dan setting) dan mencetak butir `NEEDS-HUMAN` (akun WhatsApp Business, Play Console 2 aplikasi, Firebase, kunci Play Integrity, bucket, domain dan TLS, kebijakan ToS/Privasi).
**FRD**: §7.7 Prasyarat go-live [DERIVED: id GOLIVE-01]

#### Scenario: Staging lulus
- **WHEN** skrip dijalankan pada staging yang disiapkan
- **THEN** semua butir otomatis lulus dan daftar `NEEDS-HUMAN` dicetak
- **E2E**: hardening-release-C13 (ci-script; ci)

### Requirement: Runbook operasional dan pencabutan sesi massal (RUNBOOK-01)
Repo SHALL memuat runbook WA down (fallback FCM dan perpanjangan timer), DB failover, rollback pengaturan, dan pencabutan sesi massal, dan CLI `sessions:revoke-all` [DERIVED] SHALL mencabut semua refresh token serta menolak access token lama dengan 401 `TOKEN_EXPIRED` lewat `auth_min_iat`.
**FRD**: §7.7 Runbook [DERIVED: id RUNBOOK-01, CLI]

#### Scenario: Cabut sesi massal
- **WHEN** operator menjalankan `sessions:revoke-all`
- **THEN** semua refresh token tercabut dan access token lama ditolak 401 `TOKEN_EXPIRED` "Sesi berakhir. Masuk kembali."
- **E2E**: hardening-release-C15 (playwright; api)

#### Scenario: Runbook tersedia
- **WHEN** CI menjalankan `scripts/check-runbooks.sh`
- **THEN** keempat runbook ada dan masing-masing memuat langkah, pemilik, dan verifikasi
- **E2E**: hardening-release-C20 (ci-script; ci)

### Requirement: Audit traceability dan urutan implementasi (ORDER-85)
`scripts/check-traceability.sh` SHALL gagal bila ada id FRD tanpa baris `green` atau `deferred (alasan)` di `openspec/frd-traceability.md`, atau persyaratan tanpa id FRD tanpa penanda `[DERIVED]`; urutan implementasi mengikuti FRD §8.5.
**FRD**: §8.5, aturan traceability proyek [DERIVED: id ORDER-85]

#### Scenario: Traceability lengkap
- **WHEN** skrip dijalankan pada akhir semua change
- **THEN** semua id FRD berstatus green atau deferred dengan alasan dan tidak ada persyaratan yatim
- **E2E**: hardening-release-C14 (ci-script; ci)
