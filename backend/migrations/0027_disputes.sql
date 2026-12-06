-- disputes-refunds: kolom turunan untuk tanggapan penjual, retur, sanggah T21, laporan refund belum diterima,
-- final DELIVERY_FAILED, dan setting batas pesan sengketa pembeli. Forward-only.
ALTER TABLE disputes
  ADD COLUMN IF NOT EXISTS contest_deadline_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS return_status TEXT NOT NULL DEFAULT 'NONE' CHECK (return_status IN ('NONE','PICKED_UP','CONFIRMED')),
  ADD COLUMN IF NOT EXISTS seller_action TEXT CHECK (seller_action IN ('ACCEPT','CONTEST')),
  ADD COLUMN IF NOT EXISTS seller_responded_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS sla_alerted_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS false_claim BOOLEAN NOT NULL DEFAULT false;

ALTER TABLE disputes DROP CONSTRAINT IF EXISTS dispute_amount_chk;
ALTER TABLE disputes ADD CONSTRAINT dispute_amount_chk CHECK (
  (decision IS DISTINCT FROM 'REFUND_PARTIAL' OR decision_amount IS NOT NULL)
  AND (decision NOT IN ('REFUND_FULL','REFUND_PARTIAL') OR decision_amount > 0)
);
CREATE INDEX IF NOT EXISTS disputes_buyer_idx ON disputes (opened_by, created_at DESC);
CREATE INDEX IF NOT EXISTS disputes_order_idx ON disputes (order_id);

ALTER TABLE refund_ledger
  ADD COLUMN IF NOT EXISTS buyer_reported_not_received BOOLEAN NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS buyer_report_note TEXT,
  ADD COLUMN IF NOT EXISTS claimed_paid_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS due_flagged_at TIMESTAMPTZ;

ALTER TABLE dispute_messages ADD COLUMN IF NOT EXISTS to_role actor_type;
ALTER TABLE orders ADD COLUMN IF NOT EXISTS delivery_failed_final_at TIMESTAMPTZ;

INSERT INTO system_settings (key, value, description) VALUES
  ('dispute_buyer_message_limit', '10', '[DERIVED] Maksimal pesan pembeli per sengketa (BUY-DSP-02)')
ON CONFLICT (key) DO NOTHING;
