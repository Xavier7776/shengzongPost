ALTER TABLE private_questions
  ADD COLUMN IF NOT EXISTS mistakes INTEGER NOT NULL DEFAULT 0 CHECK (mistakes >= 0);
