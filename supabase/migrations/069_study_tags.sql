ALTER TABLE study_notes ADD COLUMN IF NOT EXISTS tags jsonb NOT NULL DEFAULT '[]'::jsonb
  CHECK (jsonb_typeof(tags)='array' AND jsonb_array_length(tags)<=32);
