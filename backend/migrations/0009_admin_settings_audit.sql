-- FRD §5.2: pengaturan global, riwayatnya, dan log audit admin; lalu hak role aplikasi.

CREATE TABLE system_settings (
  key TEXT PRIMARY KEY, value JSONB NOT NULL, description TEXT, updated_by UUID REFERENCES users(id), updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE system_settings_history (
  id BIGSERIAL PRIMARY KEY, key TEXT NOT NULL, old_value JSONB, new_value JSONB NOT NULL, changed_by UUID NOT NULL REFERENCES users(id), changed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE admin_audit_logs (
  id BIGSERIAL PRIMARY KEY, admin_id UUID NOT NULL REFERENCES users(id), action TEXT NOT NULL,
  target_type TEXT NOT NULL, target_id TEXT NOT NULL, before JSONB, after JSONB, reason TEXT, ip INET,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===== Role aplikasi dan append-only =====
-- REVOKE ... FROM PUBLIC (FRD) tidak berlaku bagi pemilik tabel/superuser, jadi aplikasi MUST terhubung
-- sebagai `daridanke_app` (atau anggotanya), bukan sebagai pemilik skema. Role ini hanya punya DML:
-- tanpa DDL, TRUNCATE, maupun UPDATE/DELETE pada tabel audit. LOGIN dan password diatur operator
-- (docs/runbook.md); migrasi hanya membuat role tanpa kredensial.
DO $$
BEGIN
  PERFORM pg_advisory_xact_lock(7283001);   -- migrasi paralel (tes) tidak berlomba membuat role
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'daridanke_app') THEN
    CREATE ROLE daridanke_app NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
  END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL;
END $$;

REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO daridanke_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO daridanke_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO daridanke_app;
-- Tabel dan sequence yang dibuat migrasi berikutnya otomatis mendapat hak DML yang sama.
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO daridanke_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE, SELECT ON SEQUENCES TO daridanke_app;

-- Append-only: cabut UPDATE/DELETE (FRD) dari PUBLIC dan dari role aplikasi.
REVOKE UPDATE, DELETE, TRUNCATE ON admin_audit_logs, order_status_history, system_settings_history FROM PUBLIC;
REVOKE UPDATE, DELETE, TRUNCATE ON admin_audit_logs, order_status_history, system_settings_history FROM daridanke_app;
