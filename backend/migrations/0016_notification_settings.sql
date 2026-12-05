-- notifications-worker: ambang yang tidak ada di FRD §4.0 ditandai [DERIVED] (design.md), dibaca dari system_settings.
INSERT INTO system_settings (key, value, description) VALUES
  ('seller_notify_extension_sec',    '300', '[DERIVED] Perpanjangan batas respons penjual saat notifikasi gagal karena platform (detik, FRD A: +5 menit)'),
  ('seller_notify_last_seen_sec',    '60',  '[DERIVED] Penjual dianggap online bila last_seen_at dalam jendela ini (detik)'),
  ('strike_seller_auto_cancel_days', '30',  '[DERIVED] Masa berlaku strike SELLER_AUTO_CANCEL (hari)')
ON CONFLICT (key) DO NOTHING;
