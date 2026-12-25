-- Dates are milliseconds since 1970, UTC. Durations are whole milliseconds.
CREATE TABLE folders (
  id TEXT PRIMARY KEY,
  parent TEXT REFERENCES folders(id),
  name TEXT NOT NULL
) STRICT;

CREATE TABLE tags (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  color TEXT NOT NULL
) STRICT;

CREATE TABLE projects (
  id TEXT PRIMARY KEY,
  folder TEXT REFERENCES folders(id),
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  language TEXT,
  favorite INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
  archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
  deleted INTEGER,
  created INTEGER NOT NULL,
  changed INTEGER NOT NULL
) STRICT;
CREATE INDEX projects_folder ON projects(folder);

CREATE TABLE project_tags (
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  tag TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (project, tag)
) STRICT, WITHOUT ROWID;
CREATE INDEX project_tags_tag ON project_tags(tag);

CREATE TABLE media (
  id TEXT PRIMARY KEY,
  project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  path TEXT NOT NULL,
  size INTEGER NOT NULL,
  modified INTEGER NOT NULL,
  signature TEXT NOT NULL,
  format TEXT NOT NULL,
  container TEXT NOT NULL,
  duration INTEGER,
  video TEXT,
  chosen TEXT REFERENCES audio_tracks(id) ON DELETE SET NULL DEFERRABLE INITIALLY DEFERRED,
  preparation TEXT NOT NULL DEFAULT 'waiting',
  created INTEGER NOT NULL
) STRICT;
CREATE INDEX media_project ON media(project);

-- Every track of a file is kept, so another one can be chosen, or a dub added, without importing again.
CREATE TABLE audio_tracks (
  id TEXT PRIMARY KEY,
  media TEXT NOT NULL REFERENCES media(id) ON DELETE CASCADE,
  stream INTEGER NOT NULL,
  details TEXT NOT NULL,
  UNIQUE (media, stream)
) STRICT;

CREATE TABLE layers (
  id TEXT PRIMARY KEY,
  media TEXT NOT NULL REFERENCES media(id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  language TEXT NOT NULL,
  source TEXT REFERENCES layers(id) ON DELETE SET NULL,
  created INTEGER NOT NULL
) STRICT;
CREATE INDEX layers_media ON layers(media);
