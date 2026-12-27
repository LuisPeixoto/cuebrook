-- A passage can start a paragraph, and a term says what it is and, for people with an office, since when and who says so.
ALTER TABLE segments ADD COLUMN paragraph INTEGER NOT NULL DEFAULT 0 CHECK (paragraph IN (0, 1));
ALTER TABLE terms ADD COLUMN category TEXT;
ALTER TABLE terms ADD COLUMN office TEXT;

-- What a review would change. It is apart from the text, that only changes when a person accepts.
CREATE TABLE suggestions (
  id TEXT PRIMARY KEY,
  layer TEXT NOT NULL REFERENCES layers(id) ON DELETE CASCADE,
  segment TEXT NOT NULL,
  place INTEGER NOT NULL,
  fix TEXT NOT NULL,
  pieces TEXT NOT NULL,
  before TEXT NOT NULL,
  detail TEXT NOT NULL,
  verdict TEXT NOT NULL
) STRICT;
CREATE INDEX suggestions_layer ON suggestions(layer, place);

-- What was understood of a text, part by part. Each one says of which text it is, so an old one is known.
CREATE TABLE studies (
  layer TEXT NOT NULL REFERENCES layers(id) ON DELETE CASCADE,
  part TEXT NOT NULL,
  body TEXT NOT NULL,
  stamp TEXT NOT NULL,
  engine TEXT NOT NULL,
  language TEXT NOT NULL,
  created INTEGER NOT NULL,
  PRIMARY KEY (layer, part)
) STRICT;

-- Names that a person said were heard right, so they are not asked again.
CREATE TABLE kept_names (
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  heard TEXT NOT NULL,
  PRIMARY KEY (project, heard)
) STRICT;

-- The meaning of each stretch of a text, as numbers, to look for it without its words. It can always be made again.
CREATE TABLE meanings (
  layer TEXT NOT NULL REFERENCES layers(id) ON DELETE CASCADE,
  segment TEXT NOT NULL,
  start INTEGER NOT NULL,
  finish INTEGER NOT NULL,
  vector BLOB NOT NULL
) STRICT;
CREATE INDEX meanings_layer ON meanings(layer);

CREATE TABLE searches (
  text TEXT PRIMARY KEY,
  created INTEGER NOT NULL
) STRICT;
