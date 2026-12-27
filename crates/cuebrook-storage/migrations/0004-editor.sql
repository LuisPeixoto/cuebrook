-- Who speaks in a file. The colour is a number of the palette of the interface.
CREATE TABLE speakers (
  id TEXT PRIMARY KEY,
  media TEXT NOT NULL REFERENCES media(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT 'guest',
  tone INTEGER NOT NULL,
  created INTEGER NOT NULL
) STRICT;
CREATE INDEX speakers_media ON speakers(media);

-- Every word of every text. It has no text of its own: it points to the segments, and follows them by itself.
CREATE VIRTUAL TABLE words USING fts5(text, content='segments', content_rowid='rowid', tokenize="unicode61 remove_diacritics 2");
INSERT INTO words(rowid, text) SELECT rowid, text FROM segments;
CREATE TRIGGER segments_in AFTER INSERT ON segments BEGIN
  INSERT INTO words(rowid, text) VALUES (new.rowid, new.text);
END;
CREATE TRIGGER segments_out AFTER DELETE ON segments BEGIN
  INSERT INTO words(words, rowid, text) VALUES ('delete', old.rowid, old.text);
END;
