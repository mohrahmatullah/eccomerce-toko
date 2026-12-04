-- auth-rbac-isolation 2.2: jendela 15 menit untuk hitungan gagal login (lockout progresif).
ALTER TABLE users ADD COLUMN last_failed_login_at TIMESTAMPTZ;

-- [DERIVED] batas login (FRD SEC-05 menyebut 5 gagal / 15 menit / progresif x2 maks 24 jam tanpa kunci setting).
INSERT INTO system_settings (key, value, description) VALUES
  ('login_max_failures',   '5',     '[DERIVED] Gagal login berturut-turut sebelum akun dikunci'),
  ('login_fail_window_sec','900',   '[DERIVED] Jendela hitungan gagal login (detik)'),
  ('login_lock_base_sec',  '900',   '[DERIVED] Lama kunci pertama (detik); tiap kunci berikutnya x2'),
  ('login_lock_max_sec',   '86400', '[DERIVED] Lama kunci maksimum (detik)');
