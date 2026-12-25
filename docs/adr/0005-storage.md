# 0005. One SQLite database, working files beside it, originals only read

**Status:** accepted, phase 2.

## Situation

Projects are unlimited, media can have tens of gigabytes, and nothing may be lost when the app or the computer stops in the middle.

## Decision

- **One database** for every project, in the data folder, so searching the whole library (phase 5) needs no opening of many files. WAL, foreign keys on, and one
  writer.
- **Numbered migrations**, each in a transaction. Before the first one that touches existing data, the database is copied with the backup function of SQLite. A
  database from a newer version is refused with a clear message, never opened "to see".
- **Working files** (audio copies and peaks) live in `projects/<id>/`, written to a temporary name and renamed. All of them can be made again from the original.
- **Originals stay where they are** and are opened only to be read. The database keeps the path, the size, the date and a **signature**: SHA-256 of the size and
  of three pieces of the file. It recognises a moved file in milliseconds, also with 40 GB.
- **An import has two steps.** The list of files enters in one transaction; preparing each one comes after and is marked when it ends. What was not marked is
  prepared again at the next opening.
- **Bin**: a deleted project keeps everything for thirty days. Removing for good deletes working files, never originals.
- Times are whole milliseconds. Dates are UTC, in milliseconds since 1970.

## Cost

A signature is not a proof that two files are equal: a change in the middle of a large file, with the same size, can pass. It is used to find files again, not to
protect them.
