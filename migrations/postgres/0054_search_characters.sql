-- The characters of the works, found by the search: a row for each name one
-- goes by, in each work it is in, so that only a work its reader may see
-- names it.
ALTER TABLE search_doc DROP CONSTRAINT search_doc_kind_check;
ALTER TABLE search_doc ADD CONSTRAINT search_doc_kind_check
    CHECK (kind IN ('work', 'person', 'episode', 'character'));

-- The trigrams of their names, where the engine has them, as the other kinds
-- have theirs.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_trgm') THEN
        CREATE INDEX IF NOT EXISTS ix_search_doc_character_trgm
            ON search_doc USING gin (norm gin_trgm_ops) WHERE kind = 'character';
    END IF;
END $$;

-- A character put on a work or taken off it marks the work, as a credit
-- does.
CREATE TRIGGER search_stale_character_ai AFTER INSERT ON media_character
    FOR EACH ROW EXECUTE FUNCTION search_mark_stale();
CREATE TRIGGER search_stale_character_ad AFTER DELETE ON media_character
    FOR EACH ROW EXECUTE FUNCTION search_mark_stale();

-- The works that have some, written again in the background from the first
-- start.
UPDATE media_item SET search_stale = 1
 WHERE search_stale = 0 AND id IN (SELECT media_id FROM media_character);
