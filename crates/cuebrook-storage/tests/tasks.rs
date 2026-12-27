use cuebrook_core::{
    AudioTrack, Format, LayerKind, MediaId, Moment, Name, Origin, Passage, Preparation, Probe, ProjectId, Segment,
    Signature, TaskState, Word,
};
use cuebrook_storage::{NewLayer, NewMedia, NewProject, NewTask, StorageError, Store, TaskKind};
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
    Passage { from, to: from + 1_000, text: text.into(), silence: 0.25, words: vec![word], language: None }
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
    let layer = store.take_task(Moment(2)).unwrap().unwrap().layer.unwrap();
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
    let layer = store.take_task(Moment(2)).unwrap().unwrap().layer.unwrap();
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
    let new = tempfile::tempdir().unwrap();
    let newest = Store::open(new.path()).unwrap().version().unwrap();
    assert_eq!((store.found_version(), store.version().unwrap()), (1, newest));
    assert!(newest > 1);
    assert_eq!(store.projects().unwrap()[0].project.name.as_str(), "Documentário do rio");
    assert!(store.tasks().unwrap().is_empty());
    assert_eq!(Store::backups(dir.path()).unwrap().len(), 1);
}

#[test]
fn what_a_service_got_is_counted_and_removing_the_project_does_not_give_it_back() {
    let (_dir, mut store, _, media) = library();
    let (month, next) = (Moment(1_000), Moment(2_000));
    let task = store.add_tasks(&[NewTask::transcription(media, "{}", Some("openai"), 0)], Moment(1)).unwrap()[0];
    store.set_sent(task, "openai", month, 5, 30_000).unwrap();
    store.set_sent(task, "openai", month, 5, 30_000).unwrap();
    store.set_sent(task, "openai", month, 5, 10_000).unwrap();
    store.set_sent(task, "openai", next, 5, 45_000).unwrap();
    assert_eq!((store.spent("openai", month).unwrap(), store.spent("openai", next).unwrap()), (30_000, 15_000));
    assert_eq!((store.task(task).unwrap().spent, store.spent("deepgram", month).unwrap()), (45_000, 0));
    store.remove_media(media, Moment(3)).unwrap();
    assert_eq!(store.spent("openai", month).unwrap(), 30_000);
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
    let layer = store.task(done).unwrap().layer.unwrap();
    let passage = Passage { from: 0, to: 900, text: "Said.".into(), silence: 0.0, words: Vec::new(), language: None };
    store.save_passage(layer, &passage).unwrap();
    let waiting = add(&mut store);
    store.forget_finished().unwrap();
    let left = store.tasks().unwrap();
    assert_eq!(left.iter().map(|task| task.id).collect::<Vec<_>>(), [done, waiting]);
    assert_eq!((left[0].forgotten, left[0].finished, left[1].forgotten), (true, None, false));
    assert_eq!(left[0].options, r#"{"model":"m","prompt":""}"#);
    assert_eq!(store.passages(layer).unwrap(), [passage]);
}

#[test]
fn a_change_of_text_is_undone_and_done_again_and_what_was_heard_never_changes() {
    let (_dir, mut store, _, media) = library();
    let task = store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let layer = store.task(task).unwrap().layer.unwrap();
    for (from, text) in [(0, " One."), (1_000, " Two."), (2_000, " Three.")] {
        store.save_passage(layer, &passage(from, text)).unwrap();
    }
    let raw = store.passages(layer).unwrap();
    store.begin_text(layer).unwrap();
    store.begin_text(layer).unwrap();
    let first = store.segments(layer).unwrap();
    assert_eq!(first.iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["One.", "Two.", "Three."]);
    // Two become one, and then the other is written by hand.
    let joined = Segment { to: 2_000, text: "One. Two.".into(), ..Segment::new(0, 2_000, "", Origin::Person) };
    store.change_text(layer, "join", &[first[0].id, first[1].id], std::slice::from_ref(&joined), Moment(2)).unwrap();
    let written = Segment { text: "3".into(), origin: Origin::Person, ..first[2].clone() };
    store.change_text(layer, "write", &[first[2].id], std::slice::from_ref(&written), Moment(3)).unwrap();
    assert_eq!(store.segments(layer).unwrap(), [joined.clone(), written]);
    assert_eq!(
        (store.undo_text(layer, false).unwrap(), store.undo_text(layer, false).unwrap()),
        (Some("write".into()), Some("join".into()))
    );
    assert_eq!((store.segments(layer).unwrap(), store.undo_text(layer, false).unwrap()), (first.clone(), None));
    assert_eq!(
        (store.undo_text(layer, true).unwrap(), store.edit_counts(layer).unwrap()),
        (Some("join".into()), (1, 1))
    );
    assert_eq!(store.segments(layer).unwrap(), [joined, first[2].clone()]);
    // Something new ends what could be done again.
    store.change_text(layer, "remove", &[first[2].id], &[], Moment(4)).unwrap();
    assert_eq!((store.undo_text(layer, true).unwrap(), store.edits(layer, 9).unwrap().len()), (None, 2));
    // A segment that is not there changes nothing.
    assert!(store.change_text(layer, "join", &[first[0].id], &[], Moment(5)).is_err());
    assert_eq!((store.segments(layer).unwrap().len(), store.edits(layer, 9).unwrap().len()), (1, 2));
    assert_eq!(store.passages(layer).unwrap(), raw);
}

#[test]
fn a_step_waits_for_the_one_before_and_leaves_with_it() {
    let (_dir, mut store, _, media) = library();
    store.set_preparation(media, Preparation::Done).unwrap();
    let first = store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let source = store.task(first).unwrap().layer;
    let step = |follows| NewTask {
        kind: TaskKind::Translate,
        layer: Some(NewLayer {
            media,
            kind: LayerKind::Translation,
            language: "en".into(),
            source,
            name: String::new(),
            engine: "m".into(),
        }),
        follows: Some(follows),
        priority: 9,
        ..NewTask::transcription(media, "{}", None, 0)
    };
    let second = store.add_tasks(&[step(first)], Moment(1)).unwrap()[0];
    let third = store.add_tasks(&[step(second)], Moment(1)).unwrap()[0];
    assert_eq!(store.take_task(Moment(2)).unwrap().unwrap().id, first, "the others are more urgent, and wait");
    assert_eq!(store.take_task(Moment(2)).unwrap(), None);
    store.move_task(first, &[TaskState::Running], TaskState::Done, Moment(3)).unwrap();
    assert_eq!(store.take_task(Moment(4)).unwrap().unwrap().id, second);
    store.move_task(second, &[TaskState::Running], TaskState::Failed, Moment(5)).unwrap();
    store.drop_followers(second, Moment(5)).unwrap();
    let third = store.task(third).unwrap();
    assert_eq!((third.state, third.problem.as_deref()), (TaskState::Cancelled, Some("step-before")));
}

#[test]
fn the_newest_version_is_in_use_and_another_can_be_chosen() {
    let (_dir, mut store, project, media) = library();
    let new = |language: &str, kind| NewLayer {
        media,
        kind,
        language: language.into(),
        source: None,
        name: String::new(),
        engine: String::new(),
    };
    let text = store.add_layer(&new("pt", LayerKind::Transcript), Moment(1)).unwrap();
    let one = store.add_layer(&new("en", LayerKind::Translation), Moment(1)).unwrap();
    let two = store.add_layer(&new("en", LayerKind::Translation), Moment(1)).unwrap();
    let french = store.add_layer(&new("fr", LayerKind::Translation), Moment(1)).unwrap();
    let chosen = |store: &Store| -> Vec<_> {
        store.layers(media).unwrap().into_iter().filter(|layer| layer.chosen).map(|layer| layer.id).collect()
    };
    assert_eq!(chosen(&store), [text, two, french]);
    store.choose_layer(one).unwrap();
    assert_eq!(chosen(&store), [text, one, french]);
    // A copy of the project has the texts, with ids of its own, and each translation follows the copy of its original.
    let said = Segment::new(0, 1_000, "Oi.", Origin::Machine);
    store.add_segments(text, std::slice::from_ref(&said)).unwrap();
    let hi = Segment { source: Some(said.id), ..Segment::new(0, 1_000, "Hi.", Origin::Machine) };
    store.add_segments(one, &[hi]).unwrap();
    let copy = store.duplicate_project(project, &Name::new("Copy").unwrap(), Moment(2)).unwrap();
    let layers = store.layers(store.media(copy).unwrap()[0].media.id).unwrap();
    let (said_again, hi_again) = (&store.segments(layers[0].id).unwrap()[0], &store.segments(layers[1].id).unwrap()[0]);
    assert_eq!((said_again.text.as_str(), hi_again.source), ("Oi.", Some(said_again.id)));
    assert_ne!(said_again.id, said.id);
}

#[test]
fn a_word_is_found_in_every_project_and_follows_each_change() {
    let (_dir, mut store, project, media) = library();
    let task = store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let layer = store.task(task).unwrap().layer.unwrap();
    let one = Segment::new(0, 900, "A comporta foi aberta duas vezes.", Origin::Machine);
    let two = Segment {
        language: Some("zh".into()),
        ..Segment::new(1_000, 1_900, "河流不会等城市做决定。", Origin::Machine)
    };
    store.add_segments(layer, &[one.clone(), two]).unwrap();
    let find = |store: &Store, text: &str| -> Vec<_> {
        store.search(text, None, 9).unwrap().into_iter().map(|found| found.segment.from).collect()
    };
    for (text, places) in [
        ("comporta", vec![0]),
        ("COMPÓRTA aber", vec![0]),
        ("porta", vec![]),
        ("aberta fechada", vec![]),
        ("城市", vec![1_000]),
        ("100%_", vec![]),
        ("\" OR *", vec![]),
        ("", vec![]),
    ] {
        assert_eq!(find(&store, text), places, "{text}");
    }
    let new = Segment { text: "A represa foi aberta.".into(), ..one.clone() };
    store.change_text(layer, "write", &[one.id], &[new], Moment(2)).unwrap();
    assert_eq!((find(&store, "comporta"), find(&store, "represa")), (vec![], vec![0]));
    store.undo_text(layer, false).unwrap();
    assert_eq!(find(&store, "comporta"), [0]);
    assert_eq!(store.search("comporta", None, 9).unwrap()[0].media, media);
    let whole = store.layers(media).unwrap()[0].language.clone();
    let chinese = &store.search("城市", None, 9).unwrap()[0];
    assert_eq!((&chinese.language, chinese.segment.language.as_deref()), (&whole, Some("zh")));
    store.move_to_bin(project, Moment(3)).unwrap();
    assert!(find(&store, "comporta").is_empty(), "what is in the bin is not searched");
    assert!(store.check().unwrap().is_empty());
}

#[test]
fn what_was_understood_stays_apart_from_the_text_and_goes_with_its_project() {
    use cuebrook_core::review::{Fix, Piece, Suggestion, Verdict};
    use cuebrook_storage::{Meaning, Study};
    let (_dir, mut store, project, media) = library();
    let task = store.add_task(media, "{}", 0, Moment(1)).unwrap();
    let layer = store.task(task).unwrap().layer.unwrap();
    let said = Segment::new(0, 900, "a comporta abriu", Origin::Machine);
    store.add_segments(layer, std::slice::from_ref(&said)).unwrap();
    let suggest = |fix| Suggestion {
        id: cuebrook_core::SuggestionId::new(),
        segment: said.id,
        fix,
        pieces: vec![Piece { from: 0, to: 1, text: "A".into() }],
        before: said.text.clone(),
        detail: String::new(),
        verdict: Verdict::Open,
    };
    let (one, two) = (suggest(Fix::Punctuation), suggest(Fix::Name));
    store.suggest(layer, &[(0, one.clone()), (1, two)]).unwrap();
    store.judge(&[one.id], Verdict::Accepted).unwrap();
    let again = suggest(Fix::Grammar);
    store.suggest(layer, &[(0, again.clone())]).unwrap();
    let left: Vec<_> = store.suggestions(layer).unwrap().iter().map(|one| (one.id, one.verdict)).collect();
    assert_eq!(left, [(one.id, Verdict::Accepted), (again.id, Verdict::Open)], "only what nobody decided leaves");
    assert_eq!(store.suggestion(again.id).unwrap(), (layer, again.clone()));
    assert_eq!(store.segments(layer).unwrap(), std::slice::from_ref(&said), "the text is as it was");

    let study = |body: &str| Study {
        part: "facts".into(),
        body: body.into(),
        stamp: "1".into(),
        engine: "gemma".into(),
        language: "pt-BR".into(),
        created: Moment(5),
    };
    store.save_study(layer, &study("[]")).unwrap();
    store.save_study(layer, &study(&format!("[\"{}\"]", said.id))).unwrap();
    store.keep_name(project, "Elena Barga").unwrap();
    store.keep_name(project, "Elena Barga").unwrap();
    assert_eq!((store.studies(layer).unwrap().len(), store.kept_names(project).unwrap().len()), (1, 1));
    assert_eq!(store.every_study("facts").unwrap().len(), 1);

    let place = |vector: Vec<i8>, from| Meaning { segment: said.id, from, to: from + 9, vector };
    store
        .set_meanings(layer, &[place(vec![127, 0, 0], 0), place(vec![90, 90, 0], 10), place(vec![0, 0, -127], 20)])
        .unwrap();
    let near = store.nearest(&[127, 0, 0], 0.5, 5, 0.05).unwrap();
    assert_eq!(near.iter().map(|one| one.from).collect::<Vec<_>>(), [0, 10]);
    // The middle of 1, 0.707, 0 and twenty times 0.5 is 0.509.
    assert!((near[0].near - 0.491).abs() < 0.01 && (near[1].near - 0.198).abs() < 0.01, "{near:?}");
    assert_eq!(store.nearest(&[127, 0, 0], 0.5, 1, 0.05).unwrap().len(), 1);

    let pack = store.pack(project).unwrap();
    let (copy, _) = store.unpack(&pack, Moment(9)).unwrap();
    let other = store.layers(store.media(copy).unwrap()[0].media.id).unwrap()[0].id;
    let segment = store.segments(other).unwrap()[0].id;
    let (theirs, body) = (store.suggestions(other).unwrap(), store.study(other, "facts").unwrap().unwrap().body);
    assert!(
        theirs.len() == 2 && theirs.iter().all(|one| one.segment == segment) && body.contains(&segment.to_string())
    );
    store.move_to_bin(project, Moment(10)).unwrap();
    assert!(
        store.nearest(&[127, 0, 0], 0.5, 5, 0.3).unwrap().is_empty() && store.every_study("facts").unwrap().len() == 1
    );

    store.save_search("a ordem sem assinatura", Moment(1)).unwrap();
    store.save_search("o sino", Moment(2)).unwrap();
    store.remove_search("nothing").unwrap();
    assert_eq!(store.searches().unwrap(), ["o sino", "a ordem sem assinatura"]);
    assert!(store.check().unwrap().is_empty());
}
