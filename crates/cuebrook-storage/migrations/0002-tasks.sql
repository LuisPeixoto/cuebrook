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
  -- transcribe, translate and the ones of later phases. The options are written as each one needs.
  kind TEXT NOT NULL DEFAULT 'transcribe',
  -- It waits for another one to be done. When that one fails or is cancelled, this one fails too.
  follows TEXT REFERENCES tasks(id) ON DELETE SET NULL,
  -- The layer where the text goes. It is what the task leaves behind. A task that makes a file has none.
  layer TEXT REFERENCES layers(id) ON DELETE CASCADE,
  state TEXT NOT NULL DEFAULT 'waiting',
  priority INTEGER NOT NULL DEFAULT 0,
  options TEXT NOT NULL,
  -- An outside service, how much it got, in milliseconds of sound or in letters, and what that costs, in millionths of a dollar.
  service TEXT,
  sent INTEGER NOT NULL DEFAULT 0,
  spent INTEGER NOT NULL DEFAULT 0,
  tries INTEGER NOT NULL DEFAULT 0,
  problem TEXT,
  interrupted INTEGER NOT NULL DEFAULT 0 CHECK (interrupted IN (0, 1)),
  -- Taken out of the list of tasks. What it heard stays.
  hidden INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
  -- Taken out of the history too. It is only the address of its transcript.
  forgotten INTEGER NOT NULL DEFAULT 0 CHECK (forgotten IN (0, 1)),
  created INTEGER NOT NULL,
  started INTEGER,
  finished INTEGER
) STRICT;
CREATE INDEX tasks_state ON tasks(state);
CREATE INDEX tasks_media ON tasks(media);

-- What was spent with each outside service in each month, in millionths of a dollar. Apart from the tasks, so removing a project does not give the limit back.
CREATE TABLE usage (
  service TEXT NOT NULL,
  month INTEGER NOT NULL,
  spent INTEGER NOT NULL,
  PRIMARY KEY (service, month)
) STRICT, WITHOUT ROWID;
