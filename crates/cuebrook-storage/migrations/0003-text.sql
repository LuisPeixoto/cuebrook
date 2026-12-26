-- Several translations into one language are told apart by name, and one of them is in use.
ALTER TABLE layers ADD COLUMN name TEXT NOT NULL DEFAULT '';
ALTER TABLE layers ADD COLUMN engine TEXT NOT NULL DEFAULT '';
ALTER TABLE layers ADD COLUMN chosen INTEGER NOT NULL DEFAULT 1 CHECK (chosen IN (0, 1));

-- The text that people read and change. In a transcript it is born from the passages, that stay as they were heard.
CREATE TABLE segments (
  id TEXT PRIMARY KEY,
  layer TEXT NOT NULL REFERENCES layers(id) ON DELETE CASCADE,
  start INTEGER NOT NULL,
  finish INTEGER NOT NULL,
  text TEXT NOT NULL,
  words TEXT NOT NULL DEFAULT '[]',
  -- The segment it translates, in another layer, and the text that one had. Not a reference: undoing brings a segment back.
  source TEXT,
  source_text TEXT,
  speaker TEXT,
  reviewed INTEGER NOT NULL DEFAULT 0 CHECK (reviewed IN (0, 1)),
  locked INTEGER NOT NULL DEFAULT 0 CHECK (locked IN (0, 1)),
  favorite INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
  note TEXT NOT NULL DEFAULT '',
  origin TEXT NOT NULL
) STRICT;
CREATE INDEX segments_layer ON segments(layer, start);

-- Every change of a text, as the segments that left and the ones that came. Undoing is the same change backwards.
CREATE TABLE edits (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  layer TEXT NOT NULL REFERENCES layers(id) ON DELETE CASCADE,
  at INTEGER NOT NULL,
  what TEXT NOT NULL,
  before TEXT NOT NULL,
  after TEXT NOT NULL,
  undone INTEGER NOT NULL DEFAULT 0 CHECK (undone IN (0, 1))
) STRICT;
CREATE INDEX edits_layer ON edits(layer, id);

CREATE TABLE glossaries (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  created INTEGER NOT NULL
) STRICT;
-- Without any project, a glossary is for all of them.
CREATE TABLE glossary_projects (
  glossary TEXT NOT NULL REFERENCES glossaries(id) ON DELETE CASCADE,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  PRIMARY KEY (glossary, project)
) STRICT, WITHOUT ROWID;
CREATE TABLE terms (
  id TEXT PRIMARY KEY,
  glossary TEXT NOT NULL REFERENCES glossaries(id) ON DELETE CASCADE,
  text TEXT NOT NULL,
  rule TEXT NOT NULL,
  translations TEXT NOT NULL DEFAULT '{}',
  wrong TEXT NOT NULL DEFAULT '[]',
  note TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX terms_glossary ON terms(glossary);

-- What a project chose for each step: the engine and how to translate. Written by who asks, and read only by it.
ALTER TABLE projects ADD COLUMN choices TEXT NOT NULL DEFAULT '{}';
