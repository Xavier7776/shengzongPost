-- A null note is an explicit unlink. Older browsers must not recreate it on import.
CREATE TABLE IF NOT EXISTS study_question_notes (
  user_id integer NOT NULL,
  question_id uuid NOT NULL,
  note_id uuid,
  PRIMARY KEY (user_id, question_id),
  FOREIGN KEY (user_id, question_id) REFERENCES private_questions(user_id, id) ON DELETE CASCADE,
  FOREIGN KEY (user_id, note_id) REFERENCES study_notes(user_id, id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS study_question_notes_reverse ON study_question_notes(user_id, note_id);

-- Keep an idempotency key per grade or historical browser/day aggregate.
-- Totals survive question deletion. No question text or answer is stored here.
CREATE TABLE IF NOT EXISTS study_practice_events (
  user_id integer NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  event_id text NOT NULL CHECK (length(event_id) BETWEEN 1 AND 64),
  study_date date NOT NULL,
  attempts integer NOT NULL CHECK (attempts > 0),
  correct integer NOT NULL CHECK (correct BETWEEN 0 AND attempts),
  PRIMARY KEY (user_id, event_id)
);

CREATE INDEX IF NOT EXISTS study_practice_events_daily ON study_practice_events(user_id, study_date);
