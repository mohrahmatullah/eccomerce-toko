-- FRD §5.2: templat WA, outbox notifikasi, antrean job (SKIP LOCKED di Postgres).
CREATE TABLE wa_templates (
  name TEXT PRIMARY KEY, language TEXT NOT NULL DEFAULT 'id', category TEXT NOT NULL CHECK (category IN ('UTILITY','AUTHENTICATION','MARKETING')),
  body_preview TEXT NOT NULL, variables JSONB NOT NULL, meta_status TEXT NOT NULL DEFAULT 'PENDING', is_active BOOLEAN NOT NULL DEFAULT true,
  updated_by UUID REFERENCES users(id), updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE notification_outbox (
  id UUID PRIMARY KEY, channel notif_channel NOT NULL, to_user_id UUID REFERENCES users(id), to_address TEXT NOT NULL,
  order_id UUID REFERENCES orders(id), template TEXT NOT NULL, params JSONB NOT NULL,
  status notif_status NOT NULL DEFAULT 'QUEUED', attempts INT NOT NULL DEFAULT 0, next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  provider_message_id TEXT, error_code TEXT, error_detail TEXT,
  sent_at TIMESTAMPTZ, delivered_at TIMESTAMPTZ, read_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX outbox_due_idx ON notification_outbox (next_attempt_at) WHERE status IN ('QUEUED','FAILED') AND attempts < 8;
CREATE INDEX outbox_msgid_idx ON notification_outbox (provider_message_id);

CREATE TABLE jobs (
  id UUID PRIMARY KEY, job_type TEXT NOT NULL, run_at TIMESTAMPTZ NOT NULL,
  payload JSONB NOT NULL, dedupe_key TEXT UNIQUE, status job_status NOT NULL DEFAULT 'PENDING',
  attempts INT NOT NULL DEFAULT 0, last_error TEXT, locked_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX jobs_due_idx ON jobs (run_at) WHERE status='PENDING';
