-- Projects that only open with a password. A closed one is not in the other tables: it is a file of its own, and here is only what the list shows.
CREATE TABLE vaults (
  project TEXT PRIMARY KEY,
  -- The key that closes it. It opens nothing.
  public TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  media INTEGER NOT NULL DEFAULT 0,
  -- When it was closed. Null while it is open.
  closed INTEGER
) STRICT;

-- What is erased from the index of words is erased from the file too.
INSERT INTO words(words, rank) VALUES ('secure-delete', 1);
