use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, TransactionBehavior};

use crate::{Result, StorageError};

/// Each one takes the library from the version of its position to the next. A published migration is never edited.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001-library.sql"),
    include_str!("../migrations/0002-tasks.sql"),
    include_str!("../migrations/0003-text.sql"),
    include_str!("../migrations/0004-editor.sql"),
    include_str!("../migrations/0005-subtitles.sql"),
    include_str!("../migrations/0006-voices.sql"),
    include_str!("../migrations/0007-context.sql"),
    include_str!("../migrations/0008-vaults.sql"),
];

/// "Cueb": marks the file as ours, so another program's database is never migrated by mistake.
const APPLICATION: i32 = 0x4375_6562;
/// How many copies stay. The newest is the one that matters; the others cover a fault noticed late.
const BACKUPS_KEPT: usize = 5;

pub fn version(connection: &Connection) -> Result<u32> {
    Ok(connection.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

/// Gives back the version it found.
pub fn bring_up_to_date(connection: &mut Connection, path: &Path) -> Result<u32> {
    migrate(connection, path, MIGRATIONS)
}

fn migrate(connection: &mut Connection, path: &Path, migrations: &[&str]) -> Result<u32> {
    let known = u32::try_from(migrations.len()).expect("there are few migrations");
    let found = version(connection)?;
    let application: i32 = connection.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let tables: u32 = connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    if application != APPLICATION && (tables > 0 || found > 0) {
        return Err(StorageError::Damaged);
    }
    if found > known {
        return Err(StorageError::Newer { found, known });
    }
    if found == known {
        return Ok(found);
    }
    if found > 0 {
        back_up(connection, path, found)?;
    }
    // One transaction for the whole way: the library is in the old version or in the new one, never between them.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Exclusive)?;
    if version(&transaction)? != found {
        // Another window of the app did the work while this one waited.
        drop(transaction);
        return migrate(connection, path, migrations);
    }
    for migration in &migrations[found as usize..] {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, "application_id", APPLICATION)?;
    transaction.pragma_update(None, "user_version", known)?;
    transaction.commit()?;
    Ok(found)
}

pub fn back_up(connection: &Connection, path: &Path, version: u32) -> Result<()> {
    let dir = backup_dir(path);
    fs::create_dir_all(&dir)?;
    let next = backups(path)?.iter().filter_map(|path| number(path)).max().unwrap_or(0) + 1;
    let ready = dir.join(format!("{next:04}-version-{version}.db"));
    let fresh = ready.with_extension("new");
    if fresh.exists() {
        fs::remove_file(&fresh)?;
    }
    connection.backup("main", &fresh, None::<fn(rusqlite::backup::Progress)>)?;
    fs::rename(&fresh, &ready)?;
    for old in backups(path)?.iter().skip(BACKUPS_KEPT) {
        fs::remove_file(old)?;
    }
    Ok(())
}

fn backup_dir(path: &Path) -> PathBuf {
    path.with_file_name("backups")
}

fn number(path: &Path) -> Option<u32> {
    path.file_name()?.to_str()?.split_once('-')?.0.parse().ok()
}

pub fn backups(path: &Path) -> Result<Vec<PathBuf>> {
    let dir = backup_dir(path);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "db") && number(&path).is_some() {
            found.push(path);
        }
    }
    found.sort_by_key(|path| std::cmp::Reverse(number(path)));
    Ok(found)
}

pub fn restore(path: &Path, backup: &Path) -> Result<()> {
    // The copy is examined before anything moves, so a bad backup never takes the place of a bad library.
    let copy = Connection::open_with_flags(backup, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let answer: String = copy.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    let application: i32 = copy.pragma_query_value(None, "application_id", |row| row.get(0))?;
    drop(copy);
    if answer != "ok" || application != APPLICATION {
        return Err(StorageError::Damaged);
    }
    let fresh = path.with_extension("restored");
    fs::copy(backup, &fresh)?;
    fs::File::options().write(true).open(&fresh)?.sync_all()?;
    let aside = (1..).map(|n| path.with_file_name(format!("library.damaged-{n}.db"))).find(|path| !path.exists());
    let aside = aside.expect("the numbers do not end");
    // The journal goes with the file it belongs to: left behind, it would be applied to the backup.
    for suffix in ["", "-wal", "-shm"] {
        let from = with_suffix(path, suffix);
        if from.exists() {
            fs::rename(&from, with_suffix(&aside, suffix))?;
        }
    }
    fs::rename(&fresh, path)?;
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "CREATE TABLE a (x INTEGER) STRICT; INSERT INTO a VALUES (7);";
    const TWO: &str = "ALTER TABLE a ADD COLUMN y INTEGER; UPDATE a SET y = x * 2;";

    fn open(path: &Path) -> Connection {
        Connection::open(path).unwrap()
    }

    #[test]
    fn a_migration_keeps_the_data_and_leaves_a_copy_of_before() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        migrate(&mut open(&path), &path, &[ONE]).unwrap();
        assert!(backups(&path).unwrap().is_empty(), "a new library has nothing to copy");
        migrate(&mut open(&path), &path, &[ONE, TWO]).unwrap();
        let y: i64 = open(&path).query_row("SELECT y FROM a", [], |row| row.get(0)).unwrap();
        assert_eq!(y, 14);
        let copies = backups(&path).unwrap();
        assert_eq!(copies.len(), 1);
        assert_eq!(version(&open(&copies[0])).unwrap(), 1);
    }

    #[test]
    fn a_migration_that_fails_in_the_middle_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        migrate(&mut open(&path), &path, &[ONE]).unwrap();
        assert!(migrate(&mut open(&path), &path, &[ONE, TWO, "INSERT INTO nowhere VALUES (1);"]).is_err());
        let connection = open(&path);
        assert_eq!(version(&connection).unwrap(), 1);
        assert!(connection.prepare("SELECT y FROM a").is_err(), "the step that worked was undone too");
        migrate(&mut open(&path), &path, &[ONE, TWO]).unwrap();
    }

    #[test]
    fn only_the_newest_copies_stay() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        migrate(&mut open(&path), &path, &[ONE]).unwrap();
        for _ in 0..BACKUPS_KEPT + 3 {
            back_up(&open(&path), &path, 1).unwrap();
        }
        let numbers: Vec<_> = backups(&path).unwrap().iter().filter_map(|path| number(path)).collect();
        assert_eq!(numbers, [8, 7, 6, 5, 4]);
    }
}
