-- What each text chose for itself: the rules of reading and the look of subtitles.
ALTER TABLE layers ADD COLUMN options TEXT NOT NULL DEFAULT '{}';

-- The looks that a person saved, for any project.
CREATE TABLE styles (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  style TEXT NOT NULL,
  changed INTEGER NOT NULL
) STRICT;
