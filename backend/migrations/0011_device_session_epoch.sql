-- auth-rbac-isolation 2.4: access token dengan `iat` lebih lama dari epoch ini ditolak (logout, reset/ganti
-- password, reuse refresh). Per perangkat; token baru diterbitkan dengan iat >= epoch.
ALTER TABLE devices ADD COLUMN session_valid_after TIMESTAMPTZ NOT NULL DEFAULT 'epoch';
