CREATE TABLE IF NOT EXISTS private_questions (
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  id UUID NOT NULL,
  q TEXT NOT NULL CHECK (char_length(q) <= 8000),
  a TEXT NOT NULL CHECK (char_length(a) <= 32000),
  c TEXT NOT NULL CHECK (char_length(c) BETWEEN 1 AND 50),
  project TEXT NOT NULL CHECK (char_length(project) <= 80),
  fav BOOLEAN NOT NULL,
  archived BOOLEAN NOT NULL,
  images JSONB NOT NULL CHECK (jsonb_array_length(images->'q') + jsonb_array_length(images->'a') <= 8),
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, id)
);

CREATE INDEX IF NOT EXISTS private_questions_by_owner ON private_questions (user_id, created_at DESC);
