CREATE TABLE IF NOT EXISTS study_note_threads (
  user_id integer NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  id uuid NOT NULL,
  scope text NOT NULL CHECK (scope IN ('all','one','linked')),
  anchor uuid,
  title text NOT NULL,
  turns integer NOT NULL DEFAULT 1,
  updated_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id,id),
  FOREIGN KEY (user_id,anchor) REFERENCES study_notes(user_id,id) ON DELETE CASCADE,
  CHECK ((scope='all')=(anchor IS NULL))
);
CREATE INDEX IF NOT EXISTS study_threads_recent ON study_note_threads(user_id,updated_at DESC);

CREATE TABLE IF NOT EXISTS study_note_messages (
  user_id integer NOT NULL,
  thread_id uuid NOT NULL,
  seq integer NOT NULL,
  question text NOT NULL,
  answer text NOT NULL,
  sources jsonb NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id,thread_id,seq),
  FOREIGN KEY (user_id,thread_id) REFERENCES study_note_threads(user_id,id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS study_review_settings (
  user_id integer PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  goal integer NOT NULL CHECK (goal BETWEEN 1 AND 100),
  new_limit integer NOT NULL CHECK (new_limit BETWEEN 0 AND goal),
  focus text NOT NULL CHECK (length(focus) <= 60),
  weak_first boolean NOT NULL
);
CREATE TABLE IF NOT EXISTS study_review_log (
  user_id integer NOT NULL,
  note_id uuid NOT NULL,
  card_key text NOT NULL,
  attempt integer NOT NULL,
  rating text NOT NULL CHECK (rating IN ('again','hard','good')),
  reviewed_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY(user_id,note_id,card_key,attempt),
  FOREIGN KEY(user_id,note_id) REFERENCES study_notes(user_id,id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS study_review_recent ON study_review_log(user_id,reviewed_at DESC);
