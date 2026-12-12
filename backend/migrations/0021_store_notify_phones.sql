-- store-onboarding-kyc 3.5: nomor staf penerima notifikasi WA (maks 2 per toko, diverifikasi OTP ADD_STAFF_PHONE).
CREATE TABLE store_notify_phones (
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  store_id   UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
  phone_e164 TEXT NOT NULL CHECK (phone_e164 ~ '^\+62[0-9]{8,13}$'),
  verified_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (store_id, phone_e164)
);
