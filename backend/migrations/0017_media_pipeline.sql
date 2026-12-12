-- media-upload-pipeline: setting [DERIVED], bukti koordinat EXIF serah-terima, dan penanda media terpakai.
INSERT INTO system_settings (key, value, description) VALUES
  ('media_presign_ttl_sec',     '300', '[DERIVED] Masa berlaku presigned POST unggahan media (detik)'),
  ('media_signed_url_ttl_sec',  '60',  '[DERIVED] Masa berlaku signed URL baca berkas privat (detik, SEC-36: maksimum 60)')
ON CONFLICT (key) DO NOTHING;

-- Koordinat dari EXIF foto HANDOVER/DELIVERY_FAIL; berkasnya sendiri sudah dibersihkan.
CREATE TABLE media_exif_evidence (
  media_id   UUID PRIMARY KEY REFERENCES media_files(id) ON DELETE CASCADE,
  latitude   DOUBLE PRECISION NOT NULL CHECK (latitude BETWEEN -90 AND 90),
  longitude  DOUBLE PRECISION NOT NULL CHECK (longitude BETWEEN -180 AND 180),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Media dianggap terpakai bila ada baris mana pun yang merujuknya (FK ke media_files) atau menjadi sampul toko.
CREATE FUNCTION media_in_use(p_id UUID) RETURNS BOOLEAN LANGUAGE plpgsql STABLE AS $$
DECLARE r RECORD; used BOOLEAN;
BEGIN
  IF EXISTS (SELECT 1 FROM stores WHERE cover_media_id = p_id) THEN RETURN TRUE; END IF;
  FOR r IN
    SELECT cl.relname AS tbl, a.attname AS col
    FROM pg_constraint c
    JOIN pg_class cl ON cl.oid = c.conrelid
    JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = c.conkey[1]
    WHERE c.contype = 'f' AND c.confrelid = 'media_files'::regclass AND cl.relname <> 'media_exif_evidence'
  LOOP
    EXECUTE format('SELECT EXISTS (SELECT 1 FROM %I WHERE %I = $1)', r.tbl, r.col) INTO used USING p_id;
    IF used THEN RETURN TRUE; END IF;
  END LOOP;
  RETURN FALSE;
END $$;
