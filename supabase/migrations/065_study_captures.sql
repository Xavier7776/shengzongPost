ALTER TABLE study_note_images ADD COLUMN IF NOT EXISTS fingerprint text;
CREATE UNIQUE INDEX IF NOT EXISTS study_image_unique_pixels ON study_note_images (user_id,fingerprint)
  WHERE fingerprint IS NOT NULL;

CREATE TABLE IF NOT EXISTS study_note_inbox (
  user_id integer NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  id uuid NOT NULL,
  image text NOT NULL CHECK (length(image) <= 3600000),
  fingerprint text NOT NULL,
  plan jsonb,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, id),
  UNIQUE (user_id, fingerprint)
);

CREATE TABLE IF NOT EXISTS study_note_versions (
  user_id integer NOT NULL,
  note_id uuid NOT NULL,
  revision integer NOT NULL,
  title text NOT NULL,
  folder text NOT NULL,
  body jsonb NOT NULL,
  quiz jsonb NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, note_id, revision),
  FOREIGN KEY (user_id, note_id) REFERENCES study_notes(user_id,id) ON DELETE CASCADE
);
