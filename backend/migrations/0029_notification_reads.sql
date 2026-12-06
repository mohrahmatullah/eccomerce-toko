-- seller-landing-dashboard: penanda dibaca per pengguna atas baris notification_outbox [DERIVED].
CREATE TABLE notification_reads (
  user_id   UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  outbox_id UUID NOT NULL REFERENCES notification_outbox(id) ON DELETE CASCADE,
  read_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, outbox_id)
);
CREATE INDEX notification_outbox_user_fcm_idx ON notification_outbox (to_user_id, created_at DESC, id DESC)
  WHERE channel = 'FCM';
