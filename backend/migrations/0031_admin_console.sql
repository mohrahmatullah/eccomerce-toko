-- admin-console (ADM-ANN-01): pengumuman banner [DERIVED]. Satu tabel; aturan isi dijaga CHECK agar berlaku
-- juga bagi jalur selain API.
CREATE TABLE announcements (
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  title      TEXT NOT NULL CHECK (char_length(title) BETWEEN 3 AND 80),
  body       TEXT NOT NULL CHECK (char_length(body) <= 300),
  severity   TEXT NOT NULL CHECK (severity IN ('INFO','WARNING')),
  audience   TEXT NOT NULL CHECK (audience IN ('BUYER','SELLER','ALL')),
  starts_at  TIMESTAMPTZ NOT NULL,
  ends_at    TIMESTAMPTZ NOT NULL,
  is_active  BOOLEAN NOT NULL DEFAULT true,
  created_by UUID REFERENCES users(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT announcements_range_chk CHECK (ends_at > starts_at)
);
CREATE INDEX announcements_active_idx ON announcements (starts_at, ends_at) WHERE is_active;
