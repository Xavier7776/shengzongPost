ALTER TABLE study_notes ADD COLUMN IF NOT EXISTS deleted_at timestamptz;
ALTER TABLE study_note_images ADD COLUMN IF NOT EXISTS removed_at timestamptz;
ALTER TABLE study_note_versions ADD COLUMN IF NOT EXISTS tags jsonb;
ALTER TABLE study_note_versions ADD COLUMN IF NOT EXISTS image_ids uuid[];

CREATE OR REPLACE VIEW study_live_notes WITH (security_invoker=true) AS
  SELECT * FROM study_notes WHERE deleted_at IS NULL;
CREATE OR REPLACE VIEW study_live_threads WITH (security_invoker=true) AS
  SELECT t.* FROM study_note_threads t WHERE anchor IS NULL OR EXISTS
    (SELECT 1 FROM study_live_notes n WHERE n.user_id=t.user_id AND n.id=t.anchor);

CREATE OR REPLACE FUNCTION study_record_version() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF (OLD.title,OLD.folder,OLD.body,OLD.quiz,OLD.tags)
       IS DISTINCT FROM (NEW.title,NEW.folder,NEW.body,NEW.quiz,NEW.tags) THEN
    INSERT INTO study_note_versions(user_id,note_id,revision,title,folder,body,quiz,tags,image_ids,created_at)
    VALUES (OLD.user_id,OLD.id,OLD.revision,OLD.title,OLD.folder,OLD.body,OLD.quiz,OLD.tags,
      ARRAY(SELECT id FROM study_note_images WHERE user_id=OLD.user_id AND note_id=OLD.id AND removed_at IS NULL),OLD.updated_at);
    DELETE FROM study_note_versions WHERE user_id=OLD.user_id AND note_id=OLD.id AND revision IN
      (SELECT revision FROM study_note_versions WHERE user_id=OLD.user_id AND note_id=OLD.id ORDER BY revision DESC OFFSET 30);
  END IF;
  RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS study_snapshot ON study_notes;
CREATE TRIGGER study_snapshot BEFORE UPDATE ON study_notes FOR EACH ROW EXECUTE FUNCTION study_record_version();

-- Keep large transfers outside the ordinary write payload. Each request carries at most one part.
CREATE TABLE IF NOT EXISTS study_backup_parts (
  user_id integer NOT NULL REFERENCES study_note_spaces(id) ON DELETE CASCADE,
  transfer uuid NOT NULL,
  part integer NOT NULL,
  chunk text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY(user_id,transfer,part)
);
CREATE INDEX IF NOT EXISTS study_backup_expiry ON study_backup_parts(created_at);

CREATE OR REPLACE FUNCTION study_backup_tables() RETURNS text[] LANGUAGE sql IMMUTABLE AS $$
  SELECT ARRAY['study_notes','study_note_images','study_note_versions','study_note_inbox',
    'study_note_links','study_note_reviews','study_review_log','study_review_settings',
    'study_note_threads','study_note_messages','study_path_progress','study_insights']
$$;

CREATE OR REPLACE FUNCTION study_snapshot_json(account integer) RETURNS text LANGUAGE plpgsql STABLE AS $$
DECLARE
  tbl text;
  items jsonb;
  data jsonb := '{}'::jsonb;
BEGIN
  FOREACH tbl IN ARRAY study_backup_tables() LOOP
    EXECUTE format('SELECT jsonb_agg(to_jsonb(r)-''user_id'' ORDER BY to_jsonb(r)-''image''-''body''-''quiz''-''content'')
      FROM %I r WHERE user_id=$1',tbl) INTO items USING account;
    data := data || jsonb_build_object(tbl,coalesce(items,'[]'::jsonb));
  END LOOP;
  RETURN data::text;
END $$;

-- All tables are fixed server-side. The caller supplies no identifiers or destination user IDs.
CREATE OR REPLACE FUNCTION study_replace_snapshot(account integer, transfer_id uuid, expected text, before_hash text)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE
  tbl text;
  data jsonb;
  raw text;
BEGIN
  PERFORM 1 FROM study_note_spaces WHERE id=account FOR UPDATE;
  SELECT string_agg(chunk,'' ORDER BY part) INTO raw FROM study_backup_parts
    WHERE user_id=account AND transfer=transfer_id;
  IF raw IS NULL OR encode(sha256(convert_to(raw,'UTF8')),'hex') IS DISTINCT FROM expected THEN RETURN false; END IF;
  data := raw::jsonb;
  FOREACH tbl IN ARRAY study_backup_tables() LOOP
    EXECUTE format('SELECT 1 FROM %I WHERE user_id=$1 FOR UPDATE',tbl) USING account;
  END LOOP;
  IF encode(sha256(convert_to(study_snapshot_json(account),'UTF8')),'hex') IS DISTINCT FROM before_hash THEN RETURN false; END IF;
  DELETE FROM study_notes WHERE user_id=account;
  DELETE FROM study_note_inbox WHERE user_id=account;
  DELETE FROM study_note_threads WHERE user_id=account;
  DELETE FROM study_review_settings WHERE user_id=account;
  DELETE FROM study_insights WHERE user_id=account;
  FOREACH tbl IN ARRAY study_backup_tables() LOOP
    IF jsonb_typeof(data->tbl) IS DISTINCT FROM 'array' THEN RAISE EXCEPTION 'Incomplete backup'; END IF;
    EXECUTE format('INSERT INTO %I SELECT (jsonb_populate_record(NULL::%I, r || jsonb_build_object(''user_id'',$1))).*
      FROM jsonb_array_elements($2) r',tbl,tbl) USING account,data->tbl;
  END LOOP;
  DELETE FROM study_backup_parts WHERE user_id=account AND transfer=transfer_id;
  RETURN true;
END $$;
REVOKE EXECUTE ON FUNCTION study_snapshot_json(integer),study_replace_snapshot(integer,uuid,text,text) FROM PUBLIC;
