CREATE TABLE IF NOT EXISTS study_notes (
  user_id integer NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  id uuid NOT NULL,
  title text NOT NULL CHECK (length(title) <= 120),
  folder text NOT NULL CHECK (length(folder) <= 60),
  body jsonb NOT NULL CHECK (body->>'type' = 'doc'),
  quiz jsonb NOT NULL CHECK (jsonb_typeof(quiz) = 'array'),
  revision integer NOT NULL DEFAULT 1 CHECK (revision > 0),
  updated_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, id)
);
CREATE INDEX IF NOT EXISTS study_notes_recent ON study_notes (user_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS study_note_images (
  user_id integer NOT NULL,
  note_id uuid NOT NULL,
  id uuid NOT NULL,
  image text NOT NULL CHECK (length(image) <= 3600000),
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, note_id, id),
  FOREIGN KEY (user_id, note_id) REFERENCES study_notes(user_id, id) ON DELETE CASCADE
);
