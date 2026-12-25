-- What was heard. Raw: an edit is another layer, and never changes these rows.
CREATE TABLE passages (
  layer TEXT NOT NULL REFERENCES layers(id) ON DELETE CASCADE,
  start INTEGER NOT NULL,
  finish INTEGER NOT NULL,
  text TEXT NOT NULL,
  silence REAL NOT NULL,
  words TEXT NOT NULL
) STRICT;
CREATE INDEX passages_layer ON passages(layer, start);

CREATE TABLE tasks (
  id TEXT PRIMARY KEY,
  media TEXT NOT NULL REFERENCES media(id) ON DELETE CASCADE,
  -- The layer where the passages go. It is what the task leaves behind.
  layer TEXT NOT NULL REFERENCES layers(id) ON DELETE CASCADE,
  state TEXT NOT NULL DEFAULT 'waiting',
  priority INTEGER NOT NULL DEFAULT 0,
  options TEXT NOT NULL,
  tries INTEGER NOT NULL DEFAULT 0,
  problem TEXT,
  interrupted INTEGER NOT NULL DEFAULT 0 CHECK (interrupted IN (0, 1)),
  -- Taken out of the list of tasks. What it heard stays.
  hidden INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
  created INTEGER NOT NULL,
  started INTEGER,
  finished INTEGER
) STRICT;
CREATE INDEX tasks_state ON tasks(state);
CREATE INDEX tasks_media ON tasks(media);
