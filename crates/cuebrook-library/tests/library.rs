//! The core whole, with real files and the real FFmpeg, and no window.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use cuebrook_core::{Check, Millis, Name, Preparation, ProjectId};
use cuebrook_library::{Event, ImportView, Journal, Library, Pick, Problem, Source};
use cuebrook_media::Tools;
use cuebrook_storage::NewProject;
use tempfile::TempDir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../cuebrook-media/tests/fixtures")
}

fn tools() -> Tools {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/binaries");
    let found = fs::read_dir(&dir).into_iter().flatten().flatten().find_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        let after = name.strip_suffix(std::env::consts::EXE_SUFFIX)?.strip_prefix("cuebrook-ffprobe")?.to_owned();
        after.starts_with(&format!("-{}-", std::env::consts::ARCH)).then_some(after)
    });
    Tools::inside(&dir, &found.expect("run tools/build-ffmpeg.sh before the tests")).unwrap()
}

fn journal(home: &TempDir) -> Arc<Journal> {
    Arc::new(Journal::open(home.path(), "test"))
}

fn open(home: &TempDir) -> (Library, Receiver<Event>) {
    let (send, events) = channel();
    let library =
        Library::open(home.path(), Some(tools()), journal(home), move |event| drop(send.send(event))).unwrap();
    (library, events)
}

fn wait<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "{what} took too long");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn import(library: &Library, chosen: Vec<PathBuf>) -> ImportView {
    library.start_import(chosen, true).unwrap();
    wait("the import", || Some(library.import_view()).filter(|view| !view.busy))
}

fn project(library: &Library, name: &str) -> ProjectId {
    let new = NewProject { name: Name::new(name).unwrap(), folder: None };
    library.change(|store, now| store.create_project(&new, now)).unwrap()
}

fn acceptable(view: &ImportView) -> Vec<Pick> {
    let can = |found: &cuebrook_core::Check| found.can_import();
    (0..view.files.len())
        .filter(|file| view.files[*file].found.as_ref().is_some_and(|found| can(&found.check)))
        .map(|file| Pick { file, stream: None })
        .collect()
}

fn copy_of_fixtures() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for entry in fs::read_dir(fixtures()).unwrap().flatten() {
        fs::copy(entry.path(), dir.path().join(entry.file_name())).unwrap();
    }
    dir
}

fn contents(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(dir).unwrap().flatten().map(|entry| (entry.path(), fs::read(entry.path()).unwrap())).collect()
}

fn all_done(library: &Library, id: ProjectId) -> bool {
    library.store().media(id).unwrap().iter().all(|entry| entry.media.preparation == Preparation::Done)
}

#[test]
fn a_folder_with_every_format_is_imported_and_is_there_after_closing() {
    let (home, files) = (tempfile::tempdir().unwrap(), copy_of_fixtures());
    let before = contents(files.path());
    let (library, events) = open(&home);
    let id = project(&library, "Documentário do rio");
    let view = import(&library, vec![files.path().to_owned()]);
    let count = |check| view.files.iter().filter(|file| file.found.as_ref().unwrap().check == check).count();
    assert_eq!(
        [Check::Ready, Check::ChooseTrack, Check::PictureOnly, Check::Damaged, Check::Protected].map(count),
        [17, 1, 1, 3, 1]
    );
    library.accept_import(id, &acceptable(&view)).unwrap();
    assert!(library.import_view().files.is_empty(), "the table is clean for the next one");
    // Closed at once: the preparation has just started.
    drop(library);
    assert!(events.try_iter().any(|event| event == Event::Library));

    let (library, _events) = open(&home);
    wait("the preparation", || all_done(&library, id).then_some(()));
    let view = library.project_view(id).unwrap();
    assert_eq!(view.media.len(), 19);
    assert!(view.media.iter().all(|media| media.source == Source::Here));
    assert!(view.working > 0);
    for media in &view.media {
        let wave = library.waveform(media.media.id, Millis(0), Millis(2_000), 100).unwrap();
        assert_eq!(wave.is_some(), media.media.chosen.is_some(), "{}", media.media.name);
        let picture = library.picture(media.media.id).unwrap();
        assert_eq!(picture.is_some(), media.media.probe.video.is_some(), "{:?}", media.media);
    }
    assert!(library.cover(id).unwrap().is_some());
    assert_eq!(contents(files.path()), before, "no original changed");
}

#[test]
fn what_cannot_enter_does_not_enter_by_asking() {
    let home = tempfile::tempdir().unwrap();
    let (library, _events) = open(&home);
    let id = project(&library, "a");
    let view = import(&library, vec![fixtures().join("cut-end.mp4"), fixtures().join("tone.mp3")]);
    assert_eq!(view.files.len(), 2);
    for file in [0, 9] {
        let answer = library.accept_import(id, &[Pick { file: 1, stream: None }, Pick { file, stream: None }]);
        assert_eq!(answer.unwrap_err(), Problem::NotFound);
    }
    assert!(library.store().media(id).unwrap().is_empty());
    assert_eq!(library.import_view().files.len(), 2, "the list stays, to choose again");
}

#[test]
fn a_file_that_moved_is_found_again_and_another_is_refused() {
    let (home, files) = (tempfile::tempdir().unwrap(), copy_of_fixtures());
    let (library, _events) = open(&home);
    let id = project(&library, "a");
    let path = files.path().join("clip.mp4");
    let view = import(&library, vec![path.clone()]);
    let media = library.accept_import(id, &acceptable(&view)).unwrap()[0];
    wait("the preparation", || all_done(&library, id).then_some(()));
    let moved = files.path().join("moved away.mp4");
    fs::rename(&path, &moved).unwrap();
    let source = || library.project_view(id).unwrap().media[0].source;
    assert_eq!(source(), Source::Missing);
    assert_eq!(library.relink(media, &files.path().join("clip.mov")), Err(Problem::DifferentFile));
    assert_eq!(library.relink(media, &path), Err(Problem::FileMissing));
    library.relink(media, &moved).unwrap();
    assert_eq!(source(), Source::Here);
    assert!(all_done(&library, id), "the working files are still good");
    fs::write(&moved, b"edited").unwrap();
    assert_eq!(source(), Source::Changed);
}

#[test]
fn removing_takes_the_working_files_and_leaves_the_originals() {
    let (home, files) = (tempfile::tempdir().unwrap(), copy_of_fixtures());
    let before = contents(files.path());
    let (library, _events) = open(&home);
    let id = project(&library, "a");
    let view = import(&library, vec![files.path().join("tone.mp3"), files.path().join("two-tracks.mkv")]);
    let media = library.accept_import(id, &acceptable(&view)).unwrap();
    wait("the preparation", || all_done(&library, id).then_some(()));
    let other = library.store().one_media(media[1]).unwrap().tracks[1].id;
    library.choose_track(media[1], other).unwrap();
    wait("the other track", || all_done(&library, id).then_some(()));
    let copy = library.duplicate_project(id, &Name::new("b").unwrap()).unwrap();
    wait("the copy", || all_done(&library, copy).then_some(()));

    let own = home.path().join("projects").join(id.to_string());
    fs::write(own.join("mine.txt"), "put here by hand").unwrap();
    library.remove_media(media[0]).unwrap();
    assert!(!own.join(media[0].to_string()).exists() && own.join(media[1].to_string()).exists());
    assert_eq!(library.remove_project(id), Err(Problem::NotFound), "it is not in the bin");
    library.change(|store, now| store.move_to_bin(id, now)).unwrap();
    library.remove_project(id).unwrap();
    assert!(!own.join(media[1].to_string()).exists());
    assert!(own.join("mine.txt").exists(), "what the app did not put there stays");
    assert!(library.project_view(copy).unwrap().working > 0);
    assert_eq!(contents(files.path()), before);
}

#[test]
fn lost_working_files_are_made_again_and_nobody_s_are_swept() {
    let home = tempfile::tempdir().unwrap();
    let (library, _events) = open(&home);
    let id = project(&library, "a");
    let view = import(&library, vec![fixtures().join("tone.wav")]);
    let media = library.accept_import(id, &acceptable(&view)).unwrap()[0];
    wait("the preparation", || all_done(&library, id).then_some(()));
    let own = home.path().join("projects").join(id.to_string());
    fs::remove_dir_all(&own).unwrap();
    assert_eq!(library.waveform(media, Millis(0), Millis(2_000), 10).unwrap(), None);
    wait("the waveform", || library.waveform(media, Millis(0), Millis(2_000), 10).unwrap());
    let nobody = own.join(cuebrook_core::MediaId::new().to_string());
    fs::create_dir_all(&nobody).unwrap();
    drop(library);
    let _again = open(&home);
    assert!(!nobody.exists() && own.join(media.to_string()).exists());
}

#[test]
fn only_one_app_opens_the_library() {
    let home = tempfile::tempdir().unwrap();
    let (first, _events) = open(&home);
    assert_eq!(Library::open(home.path(), None, journal(&home), |_| {}).err(), Some(Problem::AlreadyOpen));
    drop(first);
    let second = Library::open(home.path(), None, journal(&home), |_| {}).unwrap();
    assert!(!second.has_tools());
    assert_eq!(second.start_import(vec![fixtures()], true), Err(Problem::ToolsMissing));
}

#[test]
fn the_log_and_the_report_say_nothing_about_the_user() {
    let (home, files) = (tempfile::tempdir().unwrap(), copy_of_fixtures());
    let secret = files.path().join("Segredo da Helena");
    fs::create_dir(&secret).unwrap();
    let source = secret.join("Depoimento sigiloso.mp4");
    fs::copy(fixtures().join("clip.mp4"), &source).unwrap();
    let (library, _events) = open(&home);
    let id = project(&library, "Projeto sigiloso");
    let view = import(&library, vec![source.clone()]);
    let media = library.accept_import(id, &acceptable(&view)).unwrap()[0];
    wait("the preparation", || all_done(&library, id).then_some(()));
    // A failure too, because errors are where a path would leak.
    fs::remove_file(&source).unwrap();
    library.prepare_again(media).unwrap();
    wait("the failure", || {
        (library.store().one_media(media).unwrap().media.preparation == Preparation::Failed).then_some(())
    });
    assert_eq!(library.check().unwrap(), 0);
    let report = library.report().unwrap();
    for word in ["prepared", "not-prepared", "imported", "checked-library", "opened"] {
        assert!(report.contains(&format!("\"note\":\"{word}\"")), "{word} is missing from {report}");
    }
    let logs: String = fs::read_dir(home.path().join("logs"))
        .unwrap()
        .flatten()
        .map(|entry| fs::read_to_string(entry.path()).unwrap())
        .collect();
    let user = home.path().to_string_lossy().into_owned();
    for text in [&report, &logs] {
        for private in ["Segredo", "sigiloso", "Helena", "clip", ".mp4", user.as_str()] {
            assert!(!text.contains(private), "{private} is in {text}");
        }
    }
    let health = library.health().unwrap();
    assert_eq!(health.folders, [secret.to_string_lossy()]);
    assert_eq!((health.projects, health.media, health.has_tools), (1, 1, true));
}
