-- Legacy totals retain NULL details. Keep the prompt excerpt even if a question is deleted.
ALTER TABLE study_practice_events
  ADD COLUMN IF NOT EXISTS question_id uuid,
  ADD COLUMN IF NOT EXISTS answered_at timestamptz,
  ADD COLUMN IF NOT EXISTS question_title text;
