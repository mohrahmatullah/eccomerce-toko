-- notifications-worker 1.1: kanal WEBPUSH, opt-out WhatsApp (STOP), langganan Web Push, penanda
-- perpanjangan timer sekali (pengecualian adil), indeks filter admin. Forward-only.
ALTER TYPE notif_channel ADD VALUE IF NOT EXISTS 'WEBPUSH';

-- STOP: hash nomor E.164 (bukan nomor mentah) agar tabel tidak membocorkan nomor.
CREATE TABLE wa_opt_outs (
  phone_hash BYTEA PRIMARY KEY,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE web_push_subscriptions (
  id         UUID PRIMARY KEY,
  user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  endpoint   TEXT NOT NULL,
  p256dh     TEXT NOT NULL,
  auth       TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (user_id, endpoint)
);

-- Perpanjangan +5 menit hanya sekali per order (SYS-01, G8).
ALTER TABLE orders ADD COLUMN expiry_extended_at TIMESTAMPTZ;

CREATE INDEX outbox_order_idx ON notification_outbox (order_id);
CREATE INDEX outbox_status_created_idx ON notification_outbox (status, created_at DESC);
CREATE INDEX outbox_addr_idx ON notification_outbox (to_address);
