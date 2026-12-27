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
