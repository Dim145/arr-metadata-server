-- The characters of the works, found by the search: a row for each name one
-- goes by, in each work it is in, so that only a work its reader may see
-- names it.
--
-- The kinds a row may be are the table's own to say, and SQLite changes no
-- CHECK in place: the table is made again under its own name with the rows it
-- holds, whose numbers stand, so that the trigrams read off it — an FTS5
-- table whose content it is — stand too. Its indexes and its triggers went
-- with it, and are made again as they were.
CREATE TABLE search_doc_again (
    id          INTEGER PRIMARY KEY,
    kind        TEXT    NOT NULL CHECK (kind IN ('work', 'person', 'episode', 'character')),
    ref_id      TEXT    NOT NULL,
    work_id     TEXT    REFERENCES media_item (id) ON DELETE CASCADE,
    lang        TEXT,
    norm        TEXT    NOT NULL,
    text        TEXT    NOT NULL,
    popularity  REAL,
    year        INTEGER
);

INSERT INTO search_doc_again (id, kind, ref_id, work_id, lang, norm, text, popularity, year)
SELECT id, kind, ref_id, work_id, lang, norm, text, popularity, year FROM search_doc;

DROP TABLE search_doc;
ALTER TABLE search_doc_again RENAME TO search_doc;

CREATE INDEX ix_search_doc_prefix ON search_doc (kind, norm);
CREATE INDEX ix_search_doc_work ON search_doc (work_id);
CREATE INDEX ix_search_doc_person_key ON search_doc (ref_id) WHERE kind = 'person';

CREATE TRIGGER search_doc_ai AFTER INSERT ON search_doc BEGIN
    INSERT INTO search_fts (rowid, norm) VALUES (NEW.id, NEW.norm);
END;

CREATE TRIGGER search_doc_ad AFTER DELETE ON search_doc BEGIN
    INSERT INTO search_fts (search_fts, rowid, norm) VALUES ('delete', OLD.id, OLD.norm);
END;

CREATE TRIGGER search_doc_au AFTER UPDATE OF id, norm ON search_doc BEGIN
    INSERT INTO search_fts (search_fts, rowid, norm) VALUES ('delete', OLD.id, OLD.norm);
    INSERT INTO search_fts (rowid, norm) VALUES (NEW.id, NEW.norm);
END;

-- A character put on a work or taken off it marks the work, as a credit
-- does.
CREATE TRIGGER search_stale_character_ai AFTER INSERT ON media_character BEGIN
    UPDATE media_item SET search_stale = 1 WHERE id = NEW.media_id AND search_stale = 0;
END;
CREATE TRIGGER search_stale_character_ad AFTER DELETE ON media_character BEGIN
    UPDATE media_item SET search_stale = 1 WHERE id = OLD.media_id AND search_stale = 0;
END;

-- The works that have some, written again in the background from the first
-- start.
UPDATE media_item SET search_stale = 1
 WHERE search_stale = 0 AND id IN (SELECT media_id FROM media_character);
