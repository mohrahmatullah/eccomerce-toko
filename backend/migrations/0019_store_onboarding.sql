-- store-onboarding-kyc: draft wizard per penjual dan penghitung pesanan terlewat [DERIVED] (design.md Gate 0).
CREATE TABLE store_onboarding_drafts (
  owner_id   UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  step       SMALLINT NOT NULL CHECK (step BETWEEN 1 AND 4),
  data       JSONB NOT NULL DEFAULT '{}',
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE stores ADD COLUMN consecutive_missed_orders INT NOT NULL DEFAULT 0 CHECK (consecutive_missed_orders >= 0);
