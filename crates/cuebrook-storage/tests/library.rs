use std::fs;

use cuebrook_core::{
    AudioTrack, Format, Millis, Moment, Name, Preparation, Probe, Refusal, Shelf, Signature, TagColor, VideoTrack,
};
use cuebrook_storage::{NewMedia, NewProject, ProjectEdit, StorageError, Store};
use tempfile::TempDir;

const DAY: i64 = 24 * 60 * 60 * 1000;

fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

fn library() -> (TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    (dir, store)
}

fn track(stream: u32) -> AudioTrack {
    AudioTrack {
        stream,
        codec: "aac".into(),
        sample_rate: 48_000,
        channels: 2,
        bits: None,
        bit_rate: Some(192_000),
        language: Some("en".into()),
        title: None,
    }
}

fn interview() -> NewMedia {
    NewMedia {
        name: name("Entrevista 04, Tomás Reis"),
        path: "/Vídeos/dia 3/Entrevista 04.mp4".into(),
        size: 41_000_000_000,
        modified: Moment(5),
        signature: Signature("abc".into()),
        format: Format::Mp4,
        probe: Probe {
            container: "mov".into(),
            duration: Some(Millis(4_320_040)),
            audio: vec![track(1), track(2)],
            video: Some(VideoTrack {
                stream: 0,
                codec: "h264".into(),
                width: 3840,
                height: 2160,
                frame_rate: Some((30_000, 1001)),
            }),
            protected: false,
        },
        stream: Some(2),
    }
}

#[test]
fn everything_is_there_after_closing_and_opening() {
    let (dir, mut store) = library();
    let folder = store.create_folder(&name("Produção 2026"), None).unwrap();
    let project = store
        .create_project(&NewProject { name: name("Documentário do rio"), folder: Some(folder) }, Moment(1))
        .unwrap();
    let media = store.add_media(project, &[interview()], Moment(2)).unwrap()[0];
    drop(store);

    let store = Store::open(dir.path()).unwrap();
    let found = store.projects().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].media, found[0].duration), (1, Millis(4_320_040)));
    assert_eq!((found[0].project.created, found[0].project.changed), (Moment(1), Moment(2)));
    let entry = store.one_media(media).unwrap();
    assert_eq!(entry.media.probe, interview().probe);
    assert_eq!((entry.media.size, entry.media.path.as_str()), (41_000_000_000, "/Vídeos/dia 3/Entrevista 04.mp4"));
    assert_eq!(entry.media.chosen, Some(entry.tracks[1].id), "the chosen track is the second one");
    assert_eq!(store.waiting().unwrap(), [media], "nobody prepared it yet");
    assert!(store.check().unwrap().is_empty());
}

#[test]
fn an_import_enters_whole_or_not_at_all() {
    let (_dir, mut store) = library();
    let project = store.create_project(&NewProject { name: name("a"), folder: None }, Moment(1)).unwrap();
    let wrong = NewMedia { stream: Some(9), ..interview() };
    assert!(matches!(store.add_media(project, &[interview(), wrong], Moment(2)), Err(StorageError::NotFound)));
    assert!(store.media(project).unwrap().is_empty());
    assert_eq!(store.project(project).unwrap().changed, Moment(1));
}

#[test]
fn a_track_of_another_media_is_not_accepted() {
    let (_dir, mut store) = library();
    let project = store.create_project(&NewProject { name: name("a"), folder: None }, Moment(1)).unwrap();
    let ids = store.add_media(project, &[interview(), interview()], Moment(2)).unwrap();
    store.set_preparation(ids[0], Preparation::Done).unwrap();
    let (first, second) = (store.one_media(ids[0]).unwrap(), store.one_media(ids[1]).unwrap());
    assert!(store.choose_track(ids[0], second.tracks[0].id, Moment(3)).is_err());
    assert_eq!(store.one_media(ids[0]).unwrap().media.preparation, Preparation::Done);
    store.choose_track(ids[0], first.tracks[0].id, Moment(3)).unwrap();
    let changed = store.one_media(ids[0]).unwrap().media;
    assert_eq!((changed.chosen, changed.preparation), (Some(first.tracks[0].id), Preparation::Waiting));
}

#[test]
fn the_bin_keeps_for_thirty_days_and_gives_back_where_it_was() {
    let (_dir, mut store) = library();
    let project = store.create_project(&NewProject { name: name("a"), folder: None }, Moment(0)).unwrap();
    assert!(store.remove_project(project).is_err(), "only what is in the bin is removed for good");
    store.set_archived(project, true).unwrap();
    store.move_to_bin(project, Moment(100)).unwrap();
    store.move_to_bin(project, Moment(DAY)).unwrap();
    assert_eq!(store.project(project).unwrap().shelf, Shelf::Bin { since: Moment(100) });
    assert!(store.expired(Moment(99 + 30 * DAY)).unwrap().is_empty());
    assert_eq!(store.expired(Moment(100 + 30 * DAY)).unwrap(), [project]);
    store.take_from_bin(project).unwrap();
    assert_eq!(store.project(project).unwrap().shelf, Shelf::Archived);
    store.move_to_bin(project, Moment(100)).unwrap();
    store.remove_project(project).unwrap();
    assert!(store.projects().unwrap().is_empty());
}

#[test]
fn removing_a_folder_never_removes_a_project() {
    let (_dir, mut store) = library();
    let top = store.create_folder(&name("Produção"), None).unwrap();
    let middle = store.create_folder(&name("Entrevistas"), Some(top)).unwrap();
    let deep = store.create_folder(&name("Dia 3"), Some(middle)).unwrap();
    let project = store.create_project(&NewProject { name: name("a"), folder: Some(middle) }, Moment(0)).unwrap();
    assert!(matches!(store.move_folder(top, Some(deep)), Err(StorageError::Refused(Refusal::FolderInsideItself))));
    store.remove_folder(middle).unwrap();
    assert_eq!(store.project(project).unwrap().folder, Some(top));
    let folders = store.folders().unwrap();
    assert_eq!(folders.iter().find(|folder| folder.id == deep).unwrap().parent, Some(top));
    store.remove_folder(top).unwrap();
    assert_eq!(store.project(project).unwrap().folder, None);
}

#[test]
fn a_tag_is_the_same_whatever_the_case_accents_included() {
    let (_dir, mut store) = library();
    let first = store.tag(&name("Área"), TagColor::Blue).unwrap();
    assert_eq!(store.tag(&name("área"), TagColor::Red).unwrap(), first);
    assert_eq!(store.tags().unwrap().len(), 1);
    let project = store.create_project(&NewProject { name: name("a"), folder: None }, Moment(0)).unwrap();
    let edit = ProjectEdit {
        name: name("b"),
        folder: None,
        description: "Longa sobre a ponte".into(),
        language: Some("en".into()),
        tags: vec![first, first],
    };
    store.edit_project(project, &edit, Moment(9)).unwrap();
    let changed = store.project(project).unwrap();
    assert_eq!((changed.name.as_str(), changed.tags.as_slice(), changed.changed), ("b", &[first][..], Moment(9)));
    store.remove_tag(first).unwrap();
    assert!(store.project(project).unwrap().tags.is_empty());
}

#[test]
fn a_duplicate_is_independent_of_the_first() {
    let (_dir, mut store) = library();
    let tag = store.tag(&name("urgente"), TagColor::Red).unwrap();
    let project = store.create_project(&NewProject { name: name("a"), folder: None }, Moment(0)).unwrap();
    let edit =
        ProjectEdit { name: name("a"), folder: None, description: String::new(), language: None, tags: vec![tag] };
    store.edit_project(project, &edit, Moment(1)).unwrap();
    let media = store.add_media(project, &[interview()], Moment(1)).unwrap()[0];
    let copy = store.duplicate_project(project, &name("a (cópia)"), Moment(5)).unwrap();
    store.remove_media(media, Moment(6)).unwrap();
    let copied = store.media(copy).unwrap();
    assert_eq!(copied.len(), 1);
    assert_eq!(copied[0].media.chosen, Some(copied[0].tracks[1].id), "the choice of track came along");
    assert_eq!(store.project(copy).unwrap().tags, [tag]);
    assert!(store.media(project).unwrap().is_empty());
}

#[test]
fn a_library_that_is_not_ours_is_refused_and_not_touched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(Store::FILE);
    let text = b"this is a letter, not a database, and it is long enough to be read as one by mistake. ".repeat(20);
    fs::write(&path, &text).unwrap();
    assert!(matches!(Store::open(dir.path()), Err(StorageError::Damaged)));
    assert_eq!(fs::read(&path).unwrap(), text);

    fs::remove_file(&path).unwrap();
    rusqlite::Connection::open(&path).unwrap().execute_batch("CREATE TABLE notes (x)").unwrap();
    assert!(matches!(Store::open(dir.path()), Err(StorageError::Damaged)));
}

#[test]
fn a_library_of_a_newer_version_is_refused() {
    let (dir, store) = library();
    let known = store.version().unwrap();
    drop(store);
    let connection = rusqlite::Connection::open(dir.path().join(Store::FILE)).unwrap();
    connection.pragma_update(None, "user_version", known + 1).unwrap();
    drop(connection);
    let error = Store::open(dir.path()).err().unwrap();
    assert!(matches!(error, StorageError::Newer { found, known: k } if found == known + 1 && k == known));
}

#[test]
fn a_backup_takes_the_place_of_a_damaged_library_and_the_damaged_one_is_kept() {
    let (dir, mut store) = library();
    store.create_project(&NewProject { name: name("saved"), folder: None }, Moment(0)).unwrap();
    let backup = dir.path().join("copy.db");
    drop(store);
    fs::copy(dir.path().join(Store::FILE), &backup).unwrap();
    fs::write(dir.path().join(Store::FILE), b"broken").unwrap();

    let bad = dir.path().join("bad.db");
    fs::write(&bad, b"also broken".repeat(100)).unwrap();
    assert!(Store::restore(dir.path(), &bad).is_err());
    assert_eq!(fs::read(dir.path().join(Store::FILE)).unwrap(), b"broken", "a bad copy changes nothing");

    let store = Store::restore(dir.path(), &backup).unwrap();
    assert_eq!(store.projects().unwrap()[0].project.name.as_str(), "saved");
    assert_eq!(fs::read(dir.path().join("library.damaged-1.db")).unwrap(), b"broken");
}
