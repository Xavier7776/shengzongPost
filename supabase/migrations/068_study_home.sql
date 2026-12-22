-- Positive IDs refer to existing users. Negative IDs are isolated, cookie-bound visitors.
CREATE SEQUENCE IF NOT EXISTS study_guest_seq AS integer INCREMENT BY -1 MAXVALUE -1 START -1;
CREATE TABLE IF NOT EXISTS study_note_spaces (
  id integer PRIMARY KEY DEFAULT nextval('study_guest_seq'),
  account_id integer UNIQUE REFERENCES users(id) ON DELETE CASCADE,
  visitor_hash text UNIQUE,
  CHECK ((id > 0 AND account_id IS NOT NULL AND id=account_id AND visitor_hash IS NULL)
    OR (id < 0 AND account_id IS NULL AND visitor_hash IS NOT NULL))
);
INSERT INTO study_note_spaces (id,account_id)
SELECT user_id,user_id FROM (
  SELECT user_id FROM study_notes UNION SELECT user_id FROM study_note_inbox
  UNION SELECT user_id FROM study_note_threads UNION SELECT user_id FROM study_review_settings
) AS existing WHERE user_id>0 ON CONFLICT DO NOTHING;

-- Replace only the four root owner references. All note-level composite keys stay in place.
DO $$
DECLARE tbl text;
BEGIN
  FOREACH tbl IN ARRAY ARRAY['study_notes','study_note_inbox','study_note_threads','study_review_settings'] LOOP
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid=tbl::regclass AND conname=tbl||'_space_fk') THEN
      EXECUTE format('ALTER TABLE %I ADD CONSTRAINT %I FOREIGN KEY (user_id) REFERENCES study_note_spaces(id) ON DELETE CASCADE',tbl,tbl||'_space_fk');
      EXECUTE format('ALTER TABLE %I DROP CONSTRAINT %I',tbl,tbl||'_user_id_fkey');
    END IF;
  END LOOP;
END $$;

CREATE TABLE IF NOT EXISTS study_insights (
  user_id integer PRIMARY KEY REFERENCES study_note_spaces(id) ON DELETE CASCADE,
  fingerprint text NOT NULL,
  content jsonb NOT NULL,
  generated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS study_path_progress (
  user_id integer NOT NULL,
  note_id uuid NOT NULL,
  revision integer NOT NULL,
  PRIMARY KEY(user_id,note_id),
  FOREIGN KEY(user_id,note_id) REFERENCES study_notes(user_id,id) ON DELETE CASCADE
);
