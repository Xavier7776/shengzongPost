-- Old forecast forms stored the scheduled day but used the real submission
-- timestamp. Project only unedited web tasks from the three-day forecast.
-- Keep the stored day for matching a custom slot, without rewriting history.
WITH logged AS (
  SELECT r.*, (to_timestamp(r.recorded_at / 1000.0) AT TIME ZONE 'Asia/Shanghai')::date AS submitted
  FROM study_records r WHERE user_id=$1 AND NOT sync_removed
), dated AS (
  SELECT l.*, CASE
    WHEN study_date - submitted BETWEEN 1 AND 3 AND revision=1
      AND id ~ '^web:[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$'
      AND (title=ANY($2::text[]) OR EXISTS (
        SELECT 1 FROM study_plans p WHERE p.user_id=l.user_id
          AND p.snapshot->'days'->(l.study_date::text)->'extra'->>'title'=l.title
      ))
    THEN submitted ELSE study_date END AS actual_date
  FROM logged l
)
