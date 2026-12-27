# 0016. A project with a password leaves the library when it closes

- **Date**: 2026-12-27
- **Phase**: 10
- **Status**: accepted

## Context

Some recordings have to be safe from who takes the computer: sources, interviews, meetings. The library is one SQLite file with every project, and beside it there are light copies of the sound and
pictures of it.

## Decision

- **While a project is open it is as any other. When it closes, all that the app has of it goes to one encrypted file**, and leaves the database, the index of words and the folders. What was in the
  pages of the database is written over with zeros, and its journal is emptied.
- **It closes by itself** when the app closes, after some time without anyone, and at the next opening when the app was closed by force.
- **The format is the one of [age](https://age-encryption.org/v1).** Each project has a key of its own (X25519), and that key is in another file that the password opens (scrypt, 256 MB). So it can close
  without asking for the password, changing the password does not write the project again, and `age -d -i project.key project.age` opens it without this app.
- **A file to share can have a password too**, in the same format.
- **Backups never have it open.** In the copy, an open project with a password is closed.
- **There is no way back without the password.** The app says it before, asks for it twice, and refuses less than eight characters.
- **The originals are not encrypted.** They belong to the person, and the app never changes them.

## Not chosen

- **The whole database encrypted**, with SQLCipher. One password for everything, asked at every opening, and another SQLite to build for three systems.
- **The library `age`.** It brings 80 packages, most of them to translate its own messages, and one of them has nobody that looks after it. What is here are some 400 lines over the cryptography of aws-lc-rs and
  scrypt. Files go in both directions between them, and one made by that library is in the tests.

## Consequences

- An open project is not protected from who uses the computer at that moment. This protects from a stolen or a lent one.
- The name of a closed project and how many files it has are visible in the list.
- A drive of flash memory keeps old pages where no program can write over them. Who needs more turns on the encryption of the system: FileVault, BitLocker or LUKS.
- A project of many hours takes some seconds to open and to close.
