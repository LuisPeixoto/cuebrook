use cuebrook_core::{
    AudioTrack, Format, MediaId, Moment, Name, Passage, Preparation, Probe, ProjectId, Signature, TaskState, Word,
};
use cuebrook_storage::{NewMedia, NewProject, StorageError, Store};
use tempfile::TempDir;

fn library() -> (TempDir, Store, ProjectId, MediaId) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let name = Name::new("Rio").unwrap();
    let project = store.create_project(&NewProject { name: name.clone(), folder: None }, Moment(0)).unwrap();
    let track = AudioTrack {
        stream: 0,
        codec: "mp3".into(),
        sample_rate: 48_000,
        channels: 1,
        bits: None,
        bit_rate: None,
        language: None,
        title: None,
    };
    let file = NewMedia {
        name,
        path: "/a.mp3".into(),
        size: 1,
        modified: Moment(0),
        signature: Signature("a".into()),
        format: Format::Mp3,
        probe: Probe { audio: vec![track], ..Probe::default() },
        stream: None,
    };
    let media = store.add_media(project, &[file], Moment(0)).unwrap()[0];
    (dir, store, project, media)
}

fn passage(from: u64, text: &str) -> Passage {
    let word = Word { text: text.into(), from, to: from + 900, confidence: 0.5 };
    Passage { from, to: from + 1_000, text: text.into(), silence: 0.25, words: vec![word] }
}

#[test]
fn a_task_waits_for_its_sound_and_the_most_urgent_goes_first() {
    let (_dir, mut store, project, media) = library();
    let first = store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let urgent = store.add_task(media, "{}", 5, Moment(2)).unwrap();
    assert_eq!(store.take_task(Moment(3)).unwrap(), None, "the sound is not prepared");
    store.set_preparation(media, Preparation::Done).unwrap();
    store.move_to_bin(project, Moment(3)).unwrap();
    assert_eq!(store.take_task(Moment(3)).unwrap(), None, "the project is in the bin");
    store.take_from_bin(project).unwrap();
    assert_eq!(store.take_task(Moment(3)).unwrap().unwrap().id, urgent);
    assert_eq!(store.take_task(Moment(3)).unwrap().unwrap().id, first);
    assert_eq!(store.take_task(Moment(3)).unwrap(), None, "nobody gets the same twice");
}

#[test]
fn what_was_saved_survives_a_cut_and_the_task_goes_back_to_the_queue() {
    let (dir, mut store, _, media) = library();
    store.set_preparation(media, Preparation::Done).unwrap();
    let task = store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let layer = store.take_task(Moment(2)).unwrap().unwrap().layer;
    store.save_passage(layer, &passage(0, " água")).unwrap();
    store.save_passage(layer, &passage(1_000, " subiu")).unwrap();
    drop(store);

    let mut store = Store::open(dir.path()).unwrap();
    assert_eq!(store.recover_tasks().unwrap(), 1);
    let found = store.task(task).unwrap();
    assert_eq!((found.state, found.interrupted, found.saved), (TaskState::Waiting, true, 2_000));
    assert_eq!(store.passages(layer).unwrap(), [passage(0, " água"), passage(1_000, " subiu")]);
    assert!(!store.take_task(Moment(3)).unwrap().unwrap().interrupted);
}

#[test]
fn a_state_only_changes_from_where_it_was_thought_to_be() {
    let (_dir, mut store, _, media) = library();
    store.set_preparation(media, Preparation::Done).unwrap();
    let task = store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let pause = |store: &mut Store| store.move_task(task, &[TaskState::Running], TaskState::Paused, Moment(4));
    assert!(matches!(pause(&mut store), Err(StorageError::NotFound)), "it is not running");
    store.take_task(Moment(2)).unwrap();
    pause(&mut store).unwrap();
    store.move_task(task, &[TaskState::Paused], TaskState::Cancelled, Moment(5)).unwrap();
    assert_eq!(store.task(task).unwrap().finished, Some(Moment(5)));
    store.note_problem(task, "memory").unwrap();
    store.retry_task(task).unwrap();
    let again = store.task(task).unwrap();
    assert_eq!((again.state, again.tries, again.problem, again.finished), (TaskState::Waiting, 0, None, None));
}

#[test]
fn a_copy_of_a_project_takes_the_text_and_not_the_tasks() {
    let (_dir, mut store, project, media) = library();
    store.set_preparation(media, Preparation::Done).unwrap();
    store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let layer = store.take_task(Moment(2)).unwrap().unwrap().layer;
    store.save_passage(layer, &passage(0, " água")).unwrap();
    store.set_language(layer, "pt").unwrap();
    store.duplicate_project(project, &Name::new("Copy").unwrap(), Moment(3)).unwrap();
    assert_eq!(store.tasks().unwrap().len(), 1);
    store.remove_media(media, Moment(4)).unwrap();
    assert!(store.tasks().unwrap().is_empty() && store.passages(layer).unwrap().is_empty());
    let texts: i64 = rusqlite::Connection::open(store.path())
        .unwrap()
        .query_row("SELECT count(*) FROM passages", [], |row| row.get(0))
        .unwrap();
    assert_eq!(texts, 1, "the copy has its own text");
}

#[test]
fn a_library_of_version_0_2_is_brought_up_to_date_with_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let old = rusqlite::Connection::open(dir.path().join(Store::FILE)).unwrap();
    old.execute_batch(include_str!("../migrations/0001-library.sql")).unwrap();
    old.pragma_update(None, "application_id", 0x4375_6562).unwrap();
    old.pragma_update(None, "user_version", 1).unwrap();
    old.execute(
        "INSERT INTO projects (id, name, created, changed) VALUES (?1, 'Documentário do rio', 1, 2)",
        [ProjectId::new().to_string()],
    )
    .unwrap();
    drop(old);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!((store.found_version(), store.version().unwrap()), (1, 2));
    assert_eq!(store.projects().unwrap()[0].project.name.as_str(), "Documentário do rio");
    assert!(store.tasks().unwrap().is_empty());
    assert_eq!(Store::backups(dir.path()).unwrap().len(), 1);
}

#[test]
fn what_a_service_got_is_counted_and_removing_the_project_does_not_give_it_back() {
    let (_dir, mut store, _, media) = library();
    let (month, next) = (Moment(1_000), Moment(2_000));
    let task = store.add_tasks(&[media], "{}", Some("openai"), 0, Moment(1)).unwrap()[0];
    store.set_sent(task, "openai", month, 30_000).unwrap();
    store.set_sent(task, "openai", month, 30_000).unwrap();
    store.set_sent(task, "openai", month, 10_000).unwrap();
    store.set_sent(task, "openai", next, 45_000).unwrap();
    assert_eq!((store.sent("openai", month).unwrap(), store.sent("openai", next).unwrap()), (30_000, 15_000));
    assert_eq!((store.task(task).unwrap().sent, store.sent("deepgram", month).unwrap()), (45_000, 0));
    store.remove_media(media, Moment(3)).unwrap();
    assert_eq!(store.sent("openai", month).unwrap(), 30_000);
}

#[test]
fn clearing_the_history_keeps_every_transcript_and_what_is_not_over() {
    let (_dir, mut store, _, media) = library();
    let add = |store: &mut Store| store.add_task(media, r#"{"model":"m","prompt":"a name"}"#, 0, Moment(1)).unwrap();
    let (done, empty) = (add(&mut store), add(&mut store));
    for (id, state) in [(done, TaskState::Done), (empty, TaskState::Failed)] {
        store.move_task(id, &[TaskState::Waiting], TaskState::Running, Moment(2)).unwrap();
        store.move_task(id, &[TaskState::Running], state, Moment(3)).unwrap();
    }
    let layer = store.task(done).unwrap().layer;
    let passage = Passage { from: 0, to: 900, text: "Said.".into(), silence: 0.0, words: Vec::new() };
    store.save_passage(layer, &passage).unwrap();
    let waiting = add(&mut store);
    store.forget_finished().unwrap();
    let left = store.tasks().unwrap();
    assert_eq!(left.iter().map(|task| task.id).collect::<Vec<_>>(), [done, waiting]);
    assert_eq!((left[0].forgotten, left[0].finished, left[1].forgotten), (true, None, false));
    assert_eq!(left[0].options, r#"{"model":"m","prompt":""}"#);
    assert_eq!(store.passages(layer).unwrap(), [passage]);
}
