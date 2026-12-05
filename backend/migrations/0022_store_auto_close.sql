-- store-onboarding-kyc 3.2: toko ditutup otomatis setelah pesanan terlewat beruntun; ditampilkan sebagai peringatan.
ALTER TABLE stores ADD COLUMN auto_closed_at TIMESTAMPTZ;
