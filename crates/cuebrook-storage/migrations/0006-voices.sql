-- Who speaks when, as it was heard. The text has its own speakers, that people correct, and this stays.
CREATE TABLE turns (
  media TEXT NOT NULL REFERENCES media(id) ON DELETE CASCADE,
  start INTEGER NOT NULL,
  finish INTEGER NOT NULL,
  speaker TEXT NOT NULL REFERENCES speakers(id) ON DELETE CASCADE
) STRICT;
CREATE INDEX turns_media ON turns(media, start);

-- What tells a voice from the others, as a list of numbers. It says who someone is, as a fingerprint does, so it is only kept when a person
-- asks for it, never leaves in a file, and goes away with its speaker.
CREATE TABLE signatures (
  speaker TEXT PRIMARY KEY REFERENCES speakers(id) ON DELETE CASCADE,
  signature TEXT NOT NULL
) STRICT;

-- What a person chose to do to the sound of a file, and whether the text is made from what comes out. Written by who asks.
ALTER TABLE media ADD COLUMN sound TEXT NOT NULL DEFAULT '{}';

-- A file can have more than one language. Empty is the one of the whole text.
ALTER TABLE passages ADD COLUMN language TEXT;
ALTER TABLE segments ADD COLUMN language TEXT;

-- Moments that a person marked while it was recorded.
CREATE TABLE marks (
  media TEXT NOT NULL REFERENCES media(id) ON DELETE CASCADE,
  at INTEGER NOT NULL,
  note TEXT NOT NULL
) STRICT;
CREATE INDEX marks_media ON marks(media, at);

-- The treatments that a person saved, for any project.
CREATE TABLE treatments (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  treatment TEXT NOT NULL,
  changed INTEGER NOT NULL
) STRICT;
