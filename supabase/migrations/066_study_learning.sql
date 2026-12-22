-- Each confirmed link has one canonical row and is visible from both notes.
CREATE TABLE IF NOT EXISTS study_note_links (
  user_id integer NOT NULL,
  first_id uuid NOT NULL,
  second_id uuid NOT NULL,
  PRIMARY KEY (user_id, first_id, second_id),
  CHECK (first_id < second_id),
  FOREIGN KEY (user_id, first_id) REFERENCES study_notes(user_id,id) ON DELETE CASCADE,
  FOREIGN KEY (user_id, second_id) REFERENCES study_notes(user_id,id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS study_links_reverse ON study_note_links(user_id,second_id);

CREATE TABLE IF NOT EXISTS study_note_reviews (
  user_id integer NOT NULL,
  note_id uuid NOT NULL,
  card_key text NOT NULL,
  interval_minutes integer NOT NULL CHECK (interval_minutes > 0),
  due_at timestamptz NOT NULL,
  attempts integer NOT NULL DEFAULT 1,
  PRIMARY KEY (user_id,note_id,card_key),
  FOREIGN KEY (user_id,note_id) REFERENCES study_notes(user_id,id) ON DELETE CASCADE
);
